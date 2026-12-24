//! Machine à états : décide quand cliquer, sans toucher au matériel.

use crate::{
    config::{Config, Mode, Modifier, MIN_GAP_MS},
    notify::{Reason, Status},
};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

/// Tous les boutons de souris du noyau (BTN_LEFT à BTN_TASK).
const MOUSE_BUTTONS: std::ops::RangeInclusive<u16> = 0x110..=0x117;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Press(u16),
    Release(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    /// Combinaison reçue : on attend le relâchement des touches.
    Armed,
    Running {
        started: Instant,
        clicks: u64,
        next_press: Instant,
        /// Moment du relâchement si le bouton virtuel est enfoncé.
        release_at: Option<Instant>,
    },
}

pub struct Engine {
    cfg: Config,
    /// Modificateurs et boutons enfoncés, par périphérique.
    down: HashSet<(u64, u16)>,
    state: State,
    /// Dernier démarrage ou arrêt, pas encore annoncé.
    status: Option<Status>,
}

pub fn is_relevant(code: u16) -> bool {
    MOUSE_BUTTONS.contains(&code) || Modifier::ALL.iter().any(|m| m.codes().contains(&code))
}

fn random_delay(base_ms: u64, jitter_ms: u64) -> Duration {
    let (base, jitter) = (base_ms * 1000, jitter_ms * 1000);
    Duration::from_micros(fastrand::u64(base - jitter..=base + jitter))
}

fn next_delay(cfg: &Config) -> Duration {
    random_delay(cfg.interval_ms, cfg.jitter_ms)
}

/// Fin imposée par max_duration_s.
fn end(cfg: &Config, started: Instant) -> Option<Instant> {
    match cfg.max_duration_s {
        0 => None,
        s => started.checked_add(Duration::from_secs(s)),
    }
}

impl Engine {
    pub fn new(cfg: Config) -> Self {
        Self {
            cfg,
            down: HashSet::new(),
            state: State::Idle,
            status: None,
        }
    }

    /// Démarrage ou arrêt à annoncer depuis le dernier appel.
    pub fn take_status(&mut self) -> Option<Status> {
        self.status.take()
    }

    fn announce(&mut self, status: Status) {
        if self.cfg.notifications {
            self.status = Some(status);
        }
    }

    /// Change la configuration ; arrête les clics en cours.
    pub fn set_config(&mut self, cfg: Config) -> Option<Action> {
        // Annoncé selon les anciens réglages : couper les notifications pendant
        // les clics ne doit pas laisser croire qu'ils continuent.
        let action = self.stop(Reason::Config);
        self.cfg = cfg;
        action
    }

    /// Vrai si cet appui peut déclencher les clics : la configuration doit être
    /// relue avant de le traiter. Ne dépend pas des réglages actuels, qui sont
    /// peut-être périmés.
    pub fn may_trigger(&self, code: u16, pressed: bool) -> bool {
        pressed
            && self.state == State::Idle
            && MOUSE_BUTTONS.contains(&code)
            && self.down.iter().any(|(_, c)| !MOUSE_BUTTONS.contains(c))
    }

    /// Traite l'appui ou le relâchement d'une vraie touche ou d'un vrai bouton.
    pub fn input(&mut self, device: u64, code: u16, pressed: bool, now: Instant) -> Option<Action> {
        if !is_relevant(code) {
            return None;
        }
        let was_paused = self.paused();
        if pressed {
            self.down.insert((device, code));
        } else {
            self.down.remove(&(device, code));
        }

        if pressed && self.cfg.enabled && MOUSE_BUTTONS.contains(&code) {
            if self.state != State::Idle {
                return self.stop(Reason::Click);
            }
            if code == self.cfg.trigger_button.code() && self.modifiers_match() {
                self.state = State::Armed;
            }
        }
        if was_paused && !self.paused() {
            let delay = next_delay(&self.cfg);
            if let State::Running { next_press, .. } = &mut self.state {
                *next_press = now + delay;
            }
        }
        self.update(now)
    }

    /// Note une touche déjà enfoncée quand on commence à écouter un périphérique.
    pub fn already_down(&mut self, device: u64, code: u16) {
        self.down.insert((device, code));
    }

    /// Oublie un périphérique débranché et arrête tout : c'était peut-être
    /// le seul moyen d'arrêter les clics.
    pub fn remove_device(&mut self, device: u64) -> Option<Action> {
        self.down.retain(|(d, _)| *d != device);
        self.stop(Reason::Device)
    }

    /// Prochain moment où `tick` aura quelque chose à faire.
    pub fn deadline(&self) -> Option<Instant> {
        match self.state {
            State::Running {
                release_at: Some(at),
                ..
            } => Some(at),
            State::Running {
                started,
                next_press,
                ..
            } => {
                let press = (!self.paused()).then_some(next_press);
                press.into_iter().chain(end(&self.cfg, started)).min()
            }
            _ => None,
        }
    }

    pub fn tick(&mut self, now: Instant) -> Option<Action> {
        let paused = self.paused();
        let State::Running {
            started,
            clicks,
            next_press,
            release_at,
        } = &mut self.state
        else {
            return None;
        };
        let button = self.cfg.click_button.code();

        if let Some(at) = *release_at {
            if now < at {
                return None;
            }
            *release_at = None;
            *next_press = (*next_press).max(now + Duration::from_millis(MIN_GAP_MS));
            if self.cfg.max_clicks != 0 && *clicks >= self.cfg.max_clicks {
                self.stop(Reason::Clicks);
            }
            return Some(Action::Release(button));
        }

        let started = *started;
        if end(&self.cfg, started).is_some_and(|end| now >= end) {
            return self.stop(Reason::Duration);
        }
        if paused || now < *next_press {
            return None;
        }
        *clicks += 1;
        *release_at = Some(now + random_delay(self.cfg.press_ms, self.cfg.press_jitter_ms));
        *next_press = now + next_delay(&self.cfg);
        Some(Action::Press(button))
    }

    /// Applique les transitions qui dépendent des touches encore enfoncées.
    fn update(&mut self, now: Instant) -> Option<Action> {
        let hold = self.cfg.mode == Mode::Hold;
        if hold && self.state != State::Idle && !self.modifiers_match() {
            return self.stop(Reason::Keys);
        }
        if self.state == State::Armed {
            let button_down = self.down.iter().any(|(_, c)| MOUSE_BUTTONS.contains(c));
            if !button_down && (hold || self.down.is_empty()) {
                self.state = State::Running {
                    started: now,
                    clicks: 0,
                    next_press: now + next_delay(&self.cfg),
                    release_at: None,
                };
                self.announce(Status::running(&self.cfg));
            }
        }
        None
    }

    /// Arrête tout, en relâchant le bouton virtuel s'il est enfoncé.
    fn stop(&mut self, reason: Reason) -> Option<Action> {
        let state = std::mem::replace(&mut self.state, State::Idle);
        if let State::Running { clicks, .. } = state {
            self.announce(Status::Stopped {
                reason,
                clicks: Some(clicks),
            });
        }
        match state {
            State::Running {
                release_at: Some(_),
                ..
            } => Some(Action::Release(self.cfg.click_button.code())),
            _ => None,
        }
    }

    /// En mode toggle, aucun clic tant qu'un modificateur est enfoncé :
    /// les applications recevraient par exemple des Ctrl + Maj + clic.
    fn paused(&self) -> bool {
        self.cfg.mode == Mode::Toggle && self.down.iter().any(|(_, c)| !MOUSE_BUTTONS.contains(c))
    }

    /// Vrai si les modificateurs demandés, et eux seuls, sont enfoncés.
    fn modifiers_match(&self) -> bool {
        Modifier::ALL.iter().all(|m| {
            let held = self.down.iter().any(|(_, c)| m.codes().contains(c));
            held == self.cfg.modifiers.contains(m)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: u16 = 29;
    const SHIFT: u16 = 42;
    const ALT: u16 = 56;
    const LEFT: u16 = 0x110;
    const RIGHT: u16 = 0x111;
    const TRIGGER: u16 = 0x114;
    const KEYBOARD: u64 = 1;
    const MOUSE: u64 = 2;

    struct Sim {
        engine: Engine,
        now: Instant,
    }

    impl Sim {
        fn new(cfg: Config) -> Self {
            Self {
                engine: Engine::new(cfg),
                now: Instant::now(),
            }
        }
        fn set(&mut self, code: u16, pressed: bool) -> Option<Action> {
            let device = if code >= 0x110 { MOUSE } else { KEYBOARD };
            self.engine.input(device, code, pressed, self.now)
        }
        fn combo(&mut self) {
            self.set(CTRL, true);
            self.set(SHIFT, true);
            self.set(TRIGGER, true);
            self.set(TRIGGER, false);
        }
        fn release_modifiers(&mut self) {
            self.set(CTRL, false);
            self.set(SHIFT, false);
        }
        /// Avance milliseconde par milliseconde et date chaque action.
        fn run(&mut self, ms: u64) -> Vec<(Instant, Action)> {
            let mut out = vec![];
            for _ in 0..ms {
                self.now += Duration::from_millis(1);
                out.extend(self.engine.tick(self.now).map(|a| (self.now, a)));
            }
            out
        }
        fn run_until_press(&mut self) {
            while !matches!(self.run(1).first(), Some((_, Action::Press(_)))) {}
        }
    }

    fn hold() -> Config {
        Config {
            mode: Mode::Hold,
            ..Config::default()
        }
    }

    #[test]
    fn toggle_waits_for_release_then_clicks() {
        let mut s = Sim::new(Config::default());
        s.combo();
        assert!(s.run(500).is_empty());
        s.release_modifiers();
        assert!(s.run(1000).len() >= 10);
    }

    #[test]
    fn intervals_are_random_and_within_bounds() {
        let mut s = Sim::new(Config::default());
        s.combo();
        s.release_modifiers();
        let presses: Vec<_> = s
            .run(20_000)
            .into_iter()
            .filter(|(_, a)| matches!(a, Action::Press(_)))
            .map(|(t, _)| t)
            .collect();
        let gaps: HashSet<_> = presses
            .windows(2)
            .map(|w| (w[1] - w[0]).as_millis())
            .collect();
        // +1 ms : pas de la simulation.
        assert!(gaps.iter().all(|g| (70..=131).contains(g)), "{gaps:?}");
        assert!(gaps.len() > 10);
    }

    #[test]
    fn press_and_release_alternate() {
        let mut s = Sim::new(Config::default());
        s.combo();
        s.release_modifiers();
        for (i, (_, action)) in s.run(3000).into_iter().enumerate() {
            let expected = if i % 2 == 0 {
                Action::Press(LEFT)
            } else {
                Action::Release(LEFT)
            };
            assert_eq!(action, expected);
        }
    }

    #[test]
    fn real_click_stops_and_releases_button() {
        let mut s = Sim::new(Config::default());
        s.combo();
        s.release_modifiers();
        s.run_until_press();
        assert_eq!(s.set(RIGHT, true), Some(Action::Release(LEFT)));
        s.set(RIGHT, false);
        assert!(s.run(1000).is_empty());
    }

    #[test]
    fn same_combo_stops_without_restarting() {
        let mut s = Sim::new(Config::default());
        s.combo();
        s.release_modifiers();
        s.run(500);
        s.combo();
        s.release_modifiers();
        assert!(s.run(1000).is_empty());
        s.combo();
        s.release_modifiers();
        assert!(!s.run(1000).is_empty());
    }

    #[test]
    fn needs_exact_modifiers() {
        let mut s = Sim::new(Config::default());
        s.set(CTRL, true);
        s.set(TRIGGER, true);
        s.set(TRIGGER, false);
        s.set(CTRL, false);
        assert!(s.run(500).is_empty());
        s.set(ALT, true);
        s.combo();
        s.release_modifiers();
        s.set(ALT, false);
        assert!(s.run(500).is_empty());
    }

    #[test]
    fn hold_clicks_only_while_modifiers_are_held() {
        let mut s = Sim::new(hold());
        s.combo();
        s.run_until_press();
        assert_eq!(s.set(CTRL, false), Some(Action::Release(LEFT)));
        assert!(s.run(1000).is_empty());
    }

    #[test]
    fn unplugging_keyboard_stops_hold() {
        let mut s = Sim::new(hold());
        s.combo();
        s.run_until_press();
        assert_eq!(
            s.engine.remove_device(KEYBOARD),
            Some(Action::Release(LEFT))
        );
        assert!(s.run(1000).is_empty());
    }

    #[test]
    fn unplugging_mouse_stops_toggle() {
        let mut s = Sim::new(Config::default());
        s.combo();
        s.release_modifiers();
        s.run_until_press();
        assert_eq!(s.engine.remove_device(MOUSE), Some(Action::Release(LEFT)));
        assert!(s.run(1000).is_empty());
    }

    #[test]
    fn toggle_pauses_while_a_modifier_is_held() {
        let mut s = Sim::new(Config {
            max_duration_s: 0,
            ..Config::default()
        });
        s.combo();
        s.release_modifiers();
        s.run_until_press();
        s.set(CTRL, true);
        // Le bouton déjà enfoncé est relâché, puis plus rien.
        let actions: Vec<_> = s.run(1000).into_iter().map(|(_, a)| a).collect();
        assert_eq!(actions, [Action::Release(LEFT)]);
        assert_eq!(s.engine.deadline(), None);
        s.set(CTRL, false);
        assert!(s.run(69).is_empty());
        assert!(!s.run(1000).is_empty());
    }

    #[test]
    fn keys_already_held_are_taken_into_account() {
        let mut s = Sim::new(Config::default());
        s.engine.already_down(KEYBOARD, CTRL);
        s.engine.already_down(KEYBOARD, SHIFT);
        s.set(TRIGGER, true);
        s.set(TRIGGER, false);
        s.release_modifiers();
        assert!(!s.run(1000).is_empty());
    }

    /// Entrées aléatoires : les règles de base doivent tenir dans tous les cas.
    #[test]
    fn invariants_hold_with_random_input() {
        fastrand::seed(42);
        for round in 0..200 {
            let toggle = round % 2 == 0;
            let mut s = Sim::new(Config {
                max_duration_s: round % 3,
                max_clicks: round % 5 * 4,
                ..if toggle { Config::default() } else { hold() }
            });
            let mut virtual_down = false;
            for _ in 0..200 {
                let code = [CTRL, SHIFT, TRIGGER, RIGHT, ALT][fastrand::usize(..5)];
                let mut actions: Vec<_> = if fastrand::u8(..20) == 0 {
                    s.engine.remove_device(MOUSE).into_iter().collect()
                } else if fastrand::u8(..4) == 0 {
                    s.combo();
                    s.release_modifiers();
                    vec![]
                } else {
                    s.set(code, fastrand::bool()).into_iter().collect()
                };
                // combo() ignore les actions : on relit l'état réel.
                if actions.is_empty() {
                    virtual_down = matches!(
                        s.engine.state,
                        State::Running {
                            release_at: Some(_),
                            ..
                        }
                    );
                }
                let held = s.engine.down.iter().any(|(_, c)| *c < 0x110);
                actions.extend(s.run(fastrand::u64(..300)).into_iter().map(|(_, a)| a));
                for action in actions {
                    match action {
                        Action::Press(_) => {
                            assert!(!virtual_down, "double appui");
                            assert!(held != toggle, "clic avec les mauvais modificateurs");
                            virtual_down = true;
                        }
                        Action::Release(_) => {
                            assert!(virtual_down, "relâchement sans appui");
                            virtual_down = false;
                        }
                    }
                }
                // Sinon la boucle principale tournerait à vide.
                assert!(s.engine.deadline().is_none_or(|d| d > s.now));
            }
        }
    }

    #[test]
    fn disabled_ignores_combo_and_stops_clicks() {
        let off = Config {
            enabled: false,
            ..Config::default()
        };
        let mut s = Sim::new(Config::default());
        s.combo();
        s.release_modifiers();
        s.run_until_press();
        assert_eq!(s.engine.set_config(off), Some(Action::Release(LEFT)));
        s.combo();
        s.release_modifiers();
        assert!(s.run(1000).is_empty());
    }

    #[test]
    fn config_is_refreshed_only_before_a_possible_start() {
        // Même désactivé : le fichier vient peut-être d'être réactivé.
        let mut s = Sim::new(Config {
            enabled: false,
            ..Config::default()
        });
        assert!(!s.engine.may_trigger(LEFT, true));
        s.set(ALT, true);
        assert!(s.engine.may_trigger(RIGHT, true));
        assert!(!s.engine.may_trigger(RIGHT, false));
        assert!(!s.engine.may_trigger(CTRL, true));

        let mut s = Sim::new(Config::default());
        s.combo();
        assert!(!s.engine.may_trigger(LEFT, true));
    }

    #[test]
    fn config_read_on_the_triggering_click_applies_to_it() {
        let mut s = Sim::new(Config::default());
        s.set(CTRL, true);
        s.set(SHIFT, true);
        s.engine.set_config(Config {
            max_clicks: 2,
            ..Config::default()
        });
        s.set(TRIGGER, true);
        s.set(TRIGGER, false);
        s.release_modifiers();
        assert_eq!(s.run(5000).len(), 4);
    }

    #[test]
    fn left_button_no_longer_triggers_by_default() {
        let mut s = Sim::new(Config::default());
        s.set(CTRL, true);
        s.set(SHIFT, true);
        s.engine.input(MOUSE, LEFT, true, s.now);
        s.engine.input(MOUSE, LEFT, false, s.now);
        s.release_modifiers();
        assert!(s.run(1000).is_empty());
    }

    #[test]
    fn duration_limit_also_applies_during_a_pause() {
        let mut s = Sim::new(Config::default());
        s.combo();
        s.release_modifiers();
        s.run(300);
        s.set(CTRL, true);
        s.run(1000);
        // Seul réveil prévu : la fin des 10 minutes.
        assert!(s.engine.deadline().unwrap() > s.now + Duration::from_secs(590));
        s.run(600_000);
        s.set(CTRL, false);
        assert!(s.run(1000).is_empty());
    }

    #[test]
    fn default_duration_is_ten_minutes() {
        let mut s = Sim::new(Config::default());
        s.combo();
        s.release_modifiers();
        assert!(!s.run(599_000).is_empty());
        s.run(2_000);
        assert!(s.run(5_000).is_empty());
    }

    #[test]
    fn limits_stop_the_clicks() {
        let mut s = Sim::new(Config {
            max_clicks: 3,
            ..Config::default()
        });
        s.combo();
        s.release_modifiers();
        assert_eq!(s.run(5000).len(), 6);

        let mut s = Sim::new(Config {
            max_duration_s: 1,
            ..Config::default()
        });
        s.combo();
        s.release_modifiers();
        assert!(!s.run(1200).is_empty());
        assert!(s.run(2000).is_empty());
    }

    /// Lance les clics et vérifie que le démarrage est annoncé une seule fois.
    fn started(cfg: Config) -> Sim {
        let hold = cfg.mode == Mode::Hold;
        let expected = Status::running(&cfg);
        let mut s = Sim::new(cfg);
        s.combo();
        if !hold {
            assert_eq!(s.engine.take_status(), None);
            s.release_modifiers();
        }
        assert_eq!(s.engine.take_status(), Some(expected));
        assert_eq!(s.engine.take_status(), None);
        s
    }

    fn stopped(s: &mut Sim) -> (Reason, u64) {
        match s.engine.take_status() {
            Some(Status::Stopped {
                reason,
                clicks: Some(clicks),
            }) => (reason, clicks),
            other => panic!("arrêt attendu : {other:?}"),
        }
    }

    #[test]
    fn every_stop_gives_its_reason() {
        let mut s = started(Config::default());
        s.run_until_press();
        s.set(RIGHT, true);
        assert_eq!(stopped(&mut s), (Reason::Click, 1));

        let mut s = started(hold());
        s.set(CTRL, false);
        assert_eq!(stopped(&mut s), (Reason::Keys, 0));

        let mut s = started(Config::default());
        s.engine.remove_device(MOUSE);
        assert_eq!(stopped(&mut s), (Reason::Device, 0));

        let mut s = started(Config {
            max_clicks: 3,
            ..Config::default()
        });
        s.run(5000);
        assert_eq!(stopped(&mut s), (Reason::Clicks, 3));

        let mut s = started(Config {
            max_duration_s: 1,
            ..Config::default()
        });
        s.run(2000);
        assert_eq!(stopped(&mut s).0, Reason::Duration);
    }

    #[test]
    fn turning_notifications_off_still_announces_the_stop() {
        let off = Config {
            notifications: false,
            ..Config::default()
        };
        let mut s = started(Config::default());
        s.engine.set_config(off);
        assert_eq!(stopped(&mut s), (Reason::Config, 0));
        // Ensuite, plus rien.
        s.combo();
        s.release_modifiers();
        assert!(!s.run(1000).is_empty());
        s.set(LEFT, true);
        assert_eq!(s.engine.take_status(), None);
    }

    #[test]
    fn cancelled_combo_and_pauses_are_silent() {
        let mut s = Sim::new(Config::default());
        s.combo();
        s.set(RIGHT, true);
        s.set(RIGHT, false);
        s.release_modifiers();
        s.run(1000);
        assert_eq!(s.engine.take_status(), None);

        let mut s = started(Config::default());
        s.set(CTRL, true);
        s.run(500);
        s.set(CTRL, false);
        s.run(500);
        assert_eq!(s.engine.take_status(), None);
    }
}

//! InfinityClick : écoute /dev/input et envoie des clics via /dev/uinput.
//! Seuls les modificateurs et les boutons de souris sont suivis ; rien n'est enregistré.

mod config;
mod engine;
mod notify;

use config::{Button, Config, ConfigFile};
use engine::{is_relevant, Action, Engine};
use evdev::{
    uinput::VirtualDevice, AttributeSet, Device, EventType, InputEvent, KeyCode, RelativeAxisCode,
};
use notify::Publisher;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    os::fd::AsRawFd,
    path::{Path, PathBuf},
    process::ExitCode,
    time::{Duration, Instant, SystemTime},
};

const VIRTUAL_NAME: &str = "InfinityClick virtual mouse";
/// Fréquence de recherche des périphériques branchés et des changements de config.
const HOUSEKEEPING: Duration = Duration::from_secs(1);

struct Source {
    id: u64,
    path: PathBuf,
    device: Device,
}

/// Périphériques écoutés.
#[derive(Default)]
struct Inputs {
    sources: Vec<Source>,
    /// Fichiers déjà examinés mais inutiles, avec leur date de création.
    ignored: HashMap<PathBuf, SystemTime>,
    next_id: u64,
    /// Dernière erreur de chaque fichier, pour ne l'écrire qu'une fois.
    errors: HashMap<PathBuf, String>,
}

impl Inputs {
    fn report(&mut self, path: &Path, error: io::Error) {
        let message = error.to_string();
        if self.errors.get(path) != Some(&message) {
            eprintln!("lecture impossible : {} : {message}", path.display());
            self.errors.insert(path.to_owned(), message);
        }
    }

    /// Ouvre les nouveaux périphériques. Renvoie leurs touches déjà enfoncées.
    /// Un échec n'est jamais fatal : on réessaie au prochain passage.
    fn scan(&mut self) -> Vec<(u64, u16)> {
        let mut held = vec![];
        let dir = Path::new("/dev/input");
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) => {
                self.report(dir, e);
                return held;
            }
        };
        let mut seen = HashSet::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !entry.file_name().to_string_lossy().starts_with("event") {
                continue;
            }
            seen.insert(path.clone());
            let Ok(created) = entry.metadata().and_then(|m| m.created().or(m.modified())) else {
                continue;
            };
            if self.sources.iter().any(|s| s.path == path)
                || self.ignored.get(&path) == Some(&created)
            {
                continue;
            }
            let device = match Device::open(&path) {
                Ok(device) => device,
                Err(e) => {
                    self.report(&path, e);
                    continue;
                }
            };
            let useful = device.name() != Some(VIRTUAL_NAME)
                && device
                    .supported_keys()
                    .is_some_and(|keys| keys.iter().any(|k| is_relevant(k.0)));
            if !useful {
                self.ignored.insert(path, created);
                continue;
            }
            let keys = match device
                .set_nonblocking(true)
                .and_then(|()| device.get_key_state())
            {
                Ok(keys) => keys,
                Err(e) => {
                    self.report(&path, e);
                    continue;
                }
            };
            println!(
                "écoute de {} ({})",
                path.display(),
                device.name().unwrap_or("sans nom")
            );
            self.errors.remove(&path);
            self.next_id += 1;
            held.extend(
                keys.iter()
                    .filter(|k| is_relevant(k.0))
                    .map(|k| (self.next_id, k.0)),
            );
            self.sources.push(Source {
                id: self.next_id,
                path,
                device,
            });
        }
        self.ignored.retain(|path, _| seen.contains(path));
        self.errors.retain(|path, _| seen.contains(path));
        held
    }

    /// Attend un événement, au plus pendant `timeout`. Renvoie les sources prêtes.
    fn wait(&self, timeout: Duration) -> io::Result<Vec<bool>> {
        let mut fds: Vec<libc::pollfd> = self
            .sources
            .iter()
            .map(|s| libc::pollfd {
                fd: s.device.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        let ms = timeout.as_micros().div_ceil(1000) as libc::c_int;
        // SAFETY : fds est un tableau valide de fds.len() éléments pendant tout l'appel.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, ms) };
        if n < 0 {
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
            return Ok(vec![false; fds.len()]);
        }
        Ok(fds.iter().map(|f| f.revents != 0).collect())
    }
}

fn create_mouse() -> io::Result<VirtualDevice> {
    let mut keys = AttributeSet::<KeyCode>::new();
    for button in Button::ALL {
        keys.insert(KeyCode(button.code()));
    }
    // Sans axes de déplacement, le bureau ne reconnaîtrait pas une souris.
    let mut axes = AttributeSet::<RelativeAxisCode>::new();
    axes.insert(RelativeAxisCode::REL_X);
    axes.insert(RelativeAxisCode::REL_Y);
    VirtualDevice::builder()?
        .name(VIRTUAL_NAME)
        .with_keys(&keys)?
        .with_relative_axes(&axes)?
        .build()
}

fn emit(mouse: &mut VirtualDevice, action: Option<Action>) -> io::Result<()> {
    let (code, value) = match action {
        None => return Ok(()),
        Some(Action::Press(code)) => (code, 1),
        Some(Action::Release(code)) => (code, 0),
    };
    mouse.emit(&[InputEvent::new(EventType::KEY.0, code, value)])
}

fn scan(inputs: &mut Inputs, engine: &mut Engine) {
    for (id, code) in inputs.scan() {
        engine.already_down(id, code);
    }
}

/// ~/.config/InfinityClic/config.toml
fn default_config() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty())?;
    Some(PathBuf::from(home).join(".config/InfinityClic/config.toml"))
}

fn run(config_path: PathBuf) -> io::Result<()> {
    let mut mouse =
        create_mouse().map_err(|e| io::Error::new(e.kind(), format!("/dev/uinput : {e}")))?;
    let mut config = ConfigFile::open(config_path);
    let mut engine = Engine::new(config.current().clone());
    let mut publisher = Publisher::from_env();
    let mut inputs = Inputs::default();
    scan(&mut inputs, &mut engine);
    let mut next_housekeeping = Instant::now() + HOUSEKEEPING;

    loop {
        let wake = engine
            .deadline()
            .map_or(next_housekeeping, |d| d.min(next_housekeeping));
        let ready = inputs.wait(wake.saturating_duration_since(Instant::now()))?;

        // Les vraies entrées passent avant les clics : un arrêt est pris en compte aussitôt.
        let mut lost = vec![];
        for (source, _) in inputs.sources.iter_mut().zip(ready).filter(|(_, r)| *r) {
            match source.device.fetch_events() {
                Ok(events) => {
                    for ev in events {
                        // value : 0 = relâché, 1 = appuyé, 2 = répétition.
                        if ev.event_type() == EventType::KEY && ev.value() != 2 {
                            let pressed = ev.value() == 1;
                            // Réglages à jour avant tout déclenchement.
                            if engine.may_trigger(ev.code(), pressed) {
                                if let Some(cfg) = config.read() {
                                    emit(&mut mouse, engine.set_config(cfg))?;
                                }
                            }
                            let action =
                                engine.input(source.id, ev.code(), pressed, Instant::now());
                            emit(&mut mouse, action)?;
                        }
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(_) => lost.push(source.id),
            }
        }
        for id in lost {
            inputs.sources.retain(|s| s.id != id);
            emit(&mut mouse, engine.remove_device(id))?;
        }

        let action = engine.tick(Instant::now());
        emit(&mut mouse, action)?;

        if Instant::now() >= next_housekeeping {
            next_housekeeping = Instant::now() + HOUSEKEEPING;
            scan(&mut inputs, &mut engine);
            if let Some(cfg) = config.poll() {
                emit(&mut mouse, engine.set_config(cfg))?;
            }
        }

        // En dernier : annoncer ne retarde jamais un clic ni un arrêt.
        if let Some(status) = engine.take_status() {
            publisher.publish(&status);
        }
    }
}

fn main() -> ExitCode {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    let mut flag = |name: &str| {
        let found = args.first().is_some_and(|a| a == name);
        if found {
            args.remove(0);
        }
        found
    };
    let check = flag("--check");
    let init = !check && flag("--init");
    let notify = !check && !init && flag("--notify");
    if args.len() > 1 || args.iter().any(|a| a.to_string_lossy().starts_with('-')) {
        eprintln!("usage : infinityclick [--check | --init] [config.toml]");
        eprintln!("        infinityclick --notify [dossier]");
        return ExitCode::from(2);
    }
    if notify {
        let Some(dir) = args.pop().map(PathBuf::from).or_else(notify::default_dir) else {
            eprintln!("erreur : USER n'est pas défini, indique le dossier à surveiller");
            return ExitCode::from(2);
        };
        return match notify::watch(&dir) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("erreur : {} : {e}", dir.display());
                ExitCode::FAILURE
            }
        };
    }
    let Some(path) = args.pop().map(PathBuf::from).or_else(default_config) else {
        eprintln!("erreur : HOME n'est pas défini, indique le fichier de configuration");
        return ExitCode::from(2);
    };

    let result = if init {
        config::create_default(&path)
            .map(|created| {
                let state = if created {
                    "créée"
                } else {
                    "déjà présente, conservée"
                };
                println!("configuration {state} : {}", path.display());
            })
            .map_err(|e| format!("{} : {e}", path.display()))
    } else if check {
        Config::load(&path).map(|cfg| println!("configuration valide : {cfg:#?}"))
    } else {
        run(path).map_err(|e| e.to_string())
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erreur : {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    /// Crée la souris virtuelle sans cliquer. Demande l'accès à /dev/uinput :
    /// cargo test -- --ignored
    #[test]
    #[ignore]
    fn virtual_mouse_can_be_created() {
        super::create_mouse().unwrap();
    }
}

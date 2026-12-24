//! Notifications : le service écrit l'état des clics dans un fichier, et
//! `infinityclick --notify`, lancé dans la session, l'affiche.
//! Le service reste ainsi coupé de la session.

use crate::config::{Config, Mode};
use serde::{Deserialize, Serialize};
use std::{
    ffi::CString,
    fs, io,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::{ffi::OsStrExt, fs::PermissionsExt},
    },
    path::{Path, PathBuf},
    process::Command,
};

const FILE: &str = "state";
/// Durée d'affichage : brève, la bulle pourrait se trouver sous le curseur.
const EXPIRE_MS: &str = "4000";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Status {
    Running {
        mode: Mode,
        max_clicks: u64,
        max_duration_s: u64,
    },
    Stopped {
        reason: Reason,
        /// Inconnu si le service s'est arrêté pendant les clics.
        clicks: Option<u64>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    /// Un vrai clic, y compris celui de la combinaison.
    Click,
    /// Modificateurs relâchés en mode hold.
    Keys,
    Duration,
    Clicks,
    Device,
    Config,
    Service,
}

impl Status {
    pub fn running(cfg: &Config) -> Self {
        Self::Running {
            mode: cfg.mode,
            max_clicks: cfg.max_clicks,
            max_duration_s: cfg.max_duration_s,
        }
    }
}

/// Côté service : écrit l'état dans le dossier créé par systemd.
pub struct Publisher {
    dir: Option<PathBuf>,
    /// Dernière erreur, pour ne l'écrire qu'une fois.
    last_error: Option<String>,
}

impl Publisher {
    /// Sans RuntimeDirectory= dans le service, il n'y a pas de notification.
    pub fn from_env() -> Self {
        Self::new(std::env::var_os("RUNTIME_DIRECTORY").map(PathBuf::from))
    }

    fn new(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            last_error: None,
        }
    }

    /// Un échec est signalé, mais ne gêne jamais les clics.
    pub fn publish(&mut self, status: &Status) {
        let Some(dir) = &self.dir else { return };
        match write(dir, status) {
            Ok(()) => self.last_error = None,
            Err(e) => {
                let message = e.to_string();
                if self.last_error.as_ref() != Some(&message) {
                    eprintln!("notification impossible : {} : {message}", dir.display());
                    self.last_error = Some(message);
                }
            }
        }
    }
}

/// Remplace le fichier d'un coup : la session ne le voit jamais à moitié écrit.
fn write(dir: &Path, status: &Status) -> io::Result<()> {
    let text = toml::to_string(status).map_err(io::Error::other)?;
    let temporary = dir.join("state.tmp");
    fs::write(&temporary, text)?;
    fs::set_permissions(&temporary, fs::Permissions::from_mode(0o644))?;
    fs::rename(temporary, dir.join(FILE))
}

/// `Ok(None)` si le service n'a rien publié ou n'est pas lancé.
fn read(dir: &Path) -> io::Result<Option<Status>> {
    match fs::read_to_string(dir.join(FILE)) {
        Ok(text) => toml::from_str(&text).map(Some).map_err(io::Error::other),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Ce qu'il faut annoncer quand l'état passe de `previous` à `current`.
fn transition(previous: Option<&Status>, current: Option<&Status>) -> Option<Status> {
    match (previous, current) {
        (Some(Status::Running { .. }), None) => Some(Status::Stopped {
            reason: Reason::Service,
            clicks: None,
        }),
        (previous, current) if previous == current => None,
        (_, current) => current.cloned(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang {
    Fr,
    En,
}

impl Lang {
    /// Première variable non vide, dans l'ordre utilisé par le système.
    fn from_env() -> Self {
        let value = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()));
        Self::from_locale(&value.unwrap_or_default())
    }

    fn from_locale(locale: &str) -> Self {
        match locale.split(['_', '.', '@']).next() {
            Some("fr") => Self::Fr,
            _ => Self::En,
        }
    }

    fn pick<'a>(self, fr: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Fr => fr,
            Self::En => en,
        }
    }
}

/// 5988 : « 5 988 clics » ou « 5,988 clicks ».
fn count(clicks: u64, lang: Lang) -> String {
    let digits = clicks.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push_str(lang.pick("\u{202f}", ","));
        }
        out.push(digit);
    }
    // En français, zéro est au singulier.
    let singular = clicks == 1 || (clicks == 0 && lang == Lang::Fr);
    out + match singular {
        true => lang.pick(" clic", " click"),
        false => lang.pick(" clics", " clicks"),
    }
}

/// 5400 : « 1 h 30 min ».
fn duration(seconds: u64) -> String {
    [
        (seconds / 3600, "h"),
        (seconds / 60 % 60, "min"),
        (seconds % 60, "s"),
    ]
    .iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, unit)| format!("{n} {unit}"))
    .collect::<Vec<_>>()
    .join(" ")
}

/// Titre et texte de la notification.
fn text(status: &Status, lang: Lang) -> (&'static str, String) {
    match status {
        Status::Running {
            mode,
            max_clicks,
            max_duration_s,
        } => {
            let mut body = match mode {
                Mode::Toggle => lang.pick(
                    "Un clic de souris les arrête.",
                    "Any mouse click stops them.",
                ),
                Mode::Hold => lang.pick(
                    "Relâcher les touches ou cliquer les arrête.",
                    "Releasing the keys or clicking stops them.",
                ),
            }
            .to_owned();
            let mut limits = vec![];
            if *max_duration_s > 0 {
                limits.push(format!(
                    "{} {}",
                    lang.pick("dans", "in"),
                    duration(*max_duration_s)
                ));
            }
            if *max_clicks > 0 {
                limits.push(format!(
                    "{} {}",
                    lang.pick("après", "after"),
                    count(*max_clicks, lang)
                ));
            }
            if !limits.is_empty() {
                body += &format!(
                    " {} {}.",
                    lang.pick("Arrêt automatique", "Automatic stop"),
                    limits.join(lang.pick(" ou ", " or "))
                );
            }
            let title = match lang {
                Lang::Fr => "InfinityClick : clics démarrés",
                Lang::En => "InfinityClick: clicking started",
            };
            (title, body)
        }
        Status::Stopped { reason, clicks } => {
            let reason = match reason {
                Reason::Click => lang.pick("Clic de souris", "Mouse click"),
                Reason::Keys => lang.pick("Touches relâchées", "Keys released"),
                Reason::Duration => {
                    lang.pick("Durée maximale atteinte", "Maximum duration reached")
                }
                Reason::Clicks => lang.pick("Nombre de clics atteint", "Number of clicks reached"),
                Reason::Device => lang.pick("Périphérique débranché", "Device unplugged"),
                Reason::Config => lang.pick("Réglages modifiés", "Settings changed"),
                Reason::Service => lang.pick("Service arrêté", "Service stopped"),
            };
            let body = match clicks {
                Some(n) => format!("{reason} ({}).", count(*n, lang)),
                None => format!("{reason}."),
            };
            let title = match lang {
                Lang::Fr => "InfinityClick : clics arrêtés",
                Lang::En => "InfinityClick: clicking stopped",
            };
            (title, body)
        }
    }
}

/// Ferme une notification. Sans importance si elle a déjà disparu.
fn close(id: &str) {
    let _ = Command::new("busctl")
        .args(["--user", "--quiet", "call"])
        .arg("org.freedesktop.Notifications")
        .arg("/org/freedesktop/Notifications")
        .arg("org.freedesktop.Notifications")
        .args(["CloseNotification", "u", id])
        .output();
}

/// Affiche la notification à la place de la précédente. Renvoie son numéro.
/// Pas de --replace-id : KDE n'affiche rien si la précédente a déjà disparu.
fn show(status: &Status, lang: Lang, previous: Option<&str>) -> io::Result<String> {
    if let Some(id) = previous {
        close(id);
    }
    let (title, body) = text(status, lang);
    let mut command = Command::new("notify-send");
    command.args(["--app-name=InfinityClick", "--icon=input-mouse"]);
    command.args(["--transient", "--print-id", "--expire-time", EXPIRE_MS]);
    let output = command.arg(title).arg(body).output()?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(message.trim().to_owned()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Dossier publié par le service de l'utilisateur.
pub fn default_dir() -> Option<PathBuf> {
    let user = std::env::var("USER").ok().filter(|u| !u.is_empty())?;
    Some(PathBuf::from(format!("/run/infinityclick-{user}")))
}

/// Réveille le programme quand le dossier apparaît, disparaît ou change.
struct Watcher(OwnedFd);

impl Watcher {
    fn new() -> io::Result<Self> {
        // SAFETY : appel sans pointeur ; un résultat positif est un descripteur à nous.
        unsafe {
            match libc::inotify_init1(libc::IN_CLOEXEC) {
                -1 => Err(io::Error::last_os_error()),
                fd => Ok(Self(OwnedFd::from_raw_fd(fd))),
            }
        }
    }

    /// Sans effet si ce dossier est déjà surveillé.
    fn add(&self, path: &Path, mask: u32) -> io::Result<()> {
        let path = CString::new(path.as_os_str().as_bytes())?;
        // SAFETY : path est une chaîne C valide pendant tout l'appel.
        match unsafe { libc::inotify_add_watch(self.0.as_raw_fd(), path.as_ptr(), mask) } {
            -1 => Err(io::Error::last_os_error()),
            _ => Ok(()),
        }
    }

    /// Dort jusqu'au prochain changement. Son contenu est inutile : on relit le fichier.
    fn wait(&self) -> io::Result<()> {
        let mut buffer = [0u8; 4096];
        // SAFETY : buffer est accessible en écriture sur toute sa longueur.
        let n = unsafe { libc::read(self.0.as_raw_fd(), buffer.as_mut_ptr().cast(), buffer.len()) };
        if n < 0 {
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
        Ok(())
    }
}

/// Côté session : affiche les démarrages et les arrêts, sans fin.
pub fn watch(dir: &Path) -> io::Result<()> {
    let lang = Lang::from_env();
    let watcher = Watcher::new()?;
    let parent = dir.parent().unwrap_or(Path::new("/"));
    let mut previous = None;
    let mut last_id: Option<String> = None;
    let mut first = true;
    loop {
        // Surveiller avant de lire, pour ne manquer aucun changement.
        watcher.add(
            parent,
            libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVED_TO,
        )?;
        match watcher.add(dir, libc::IN_MOVED_TO) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        match read(dir) {
            Ok(current) => {
                let news = transition(previous.as_ref(), current.as_ref());
                // Au lancement, un arrêt déjà ancien n'intéresse plus personne.
                let stale = first && matches!(current, Some(Status::Stopped { .. }));
                if let Some(status) = news.filter(|_| !stale) {
                    match show(&status, lang, last_id.as_deref()) {
                        Ok(id) => last_id = Some(id).filter(|id| !id.is_empty()),
                        Err(e) => eprintln!("notify-send : {e}"),
                    }
                }
                previous = current;
            }
            Err(e) => eprintln!("état illisible, ignoré : {e}"),
        }
        first = false;
        watcher.wait()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running() -> Status {
        Status::running(&Config::default())
    }

    fn stopped(reason: Reason, clicks: u64) -> Status {
        Status::Stopped {
            reason,
            clicks: Some(clicks),
        }
    }

    #[test]
    fn state_file_round_trip() {
        let dir = std::env::temp_dir().join(format!("infinityclick-state-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(read(&dir).unwrap(), None);

        let mut publisher = Publisher::new(Some(dir.clone()));
        for status in [running(), stopped(Reason::Click, 12)] {
            publisher.publish(&status);
            assert_eq!(read(&dir).unwrap(), Some(status));
        }
        // Lisible par la session, qui n'est pas l'utilisateur du service.
        let mode = fs::metadata(dir.join(FILE)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o644);

        fs::write(dir.join(FILE), "state = \"autre\"").unwrap();
        assert!(read(&dir).is_err());
        fs::remove_dir_all(&dir).unwrap();

        // Dossier absent : signalé, sans plus.
        publisher.publish(&running());
        assert!(publisher.last_error.is_some());
    }

    #[test]
    fn announces_only_changes() {
        let (run, stop) = (running(), stopped(Reason::Click, 3));
        assert_eq!(transition(None, None), None);
        assert_eq!(transition(None, Some(&run)), Some(run.clone()));
        assert_eq!(transition(Some(&run), Some(&run)), None);
        assert_eq!(transition(Some(&run), Some(&stop)), Some(stop.clone()));
        assert_eq!(transition(Some(&stop), Some(&run)), Some(run.clone()));
        assert_eq!(transition(Some(&stop), None), None);
        assert_eq!(
            transition(Some(&run), None),
            Some(Status::Stopped {
                reason: Reason::Service,
                clicks: None
            })
        );
    }

    #[test]
    fn texts_in_both_languages() {
        let body = |status: &Status, lang| text(status, lang).1;
        assert_eq!(
            body(&running(), Lang::Fr),
            "Un clic de souris les arrête. Arrêt automatique dans 10 min."
        );
        assert_eq!(
            body(&running(), Lang::En),
            "Any mouse click stops them. Automatic stop in 10 min."
        );
        let both = Status::Running {
            mode: Mode::Hold,
            max_clicks: 50,
            max_duration_s: 5400,
        };
        assert_eq!(
            body(&both, Lang::Fr),
            "Relâcher les touches ou cliquer les arrête. \
             Arrêt automatique dans 1 h 30 min ou après 50 clics."
        );
        let unlimited = Status::Running {
            mode: Mode::Toggle,
            max_clicks: 0,
            max_duration_s: 0,
        };
        assert_eq!(body(&unlimited, Lang::En), "Any mouse click stops them.");
        let end = stopped(Reason::Duration, 5988);
        assert_eq!(
            body(&end, Lang::Fr),
            "Durée maximale atteinte (5\u{202f}988 clics)."
        );
        assert_eq!(
            body(&end, Lang::En),
            "Maximum duration reached (5,988 clicks)."
        );
    }

    #[test]
    fn counts_and_durations() {
        assert_eq!(count(0, Lang::Fr), "0 clic");
        assert_eq!(count(0, Lang::En), "0 clicks");
        assert_eq!(count(1, Lang::En), "1 click");
        assert_eq!(count(1_234_567, Lang::En), "1,234,567 clicks");
        assert_eq!(duration(90), "1 min 30 s");
        assert_eq!(duration(7200), "2 h");
    }

    #[test]
    fn language_follows_the_locale() {
        for (locale, lang) in [
            ("fr_FR.UTF-8", Lang::Fr),
            ("fr", Lang::Fr),
            ("en_US.UTF-8", Lang::En),
            ("fry_NL", Lang::En),
            ("C", Lang::En),
            ("", Lang::En),
        ] {
            assert_eq!(Lang::from_locale(locale), lang, "{locale}");
        }
    }
}

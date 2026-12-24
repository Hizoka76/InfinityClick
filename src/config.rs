//! Lecture et validation du fichier de configuration.

use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

const MAX_FILE_SIZE: u64 = 64 * 1024;
const MAX_DELAY_MS: u64 = 24 * 3600 * 1000;
/// Pause minimale entre un relâchement et l'appui suivant.
pub const MIN_GAP_MS: u64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Toggle,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Modifier {
    Ctrl,
    Shift,
    Alt,
    Super,
}

impl Modifier {
    pub const ALL: [Modifier; 4] = [Self::Ctrl, Self::Shift, Self::Alt, Self::Super];

    /// Codes evdev des touches gauche et droite.
    pub fn codes(self) -> [u16; 2] {
        match self {
            Self::Ctrl => [29, 97],
            Self::Shift => [42, 54],
            Self::Alt => [56, 100],
            Self::Super => [125, 126],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Button {
    Left,
    Right,
    Middle,
    Side,
    Extra,
}

impl Button {
    pub const ALL: [Button; 5] = [
        Self::Left,
        Self::Right,
        Self::Middle,
        Self::Side,
        Self::Extra,
    ];

    pub fn code(self) -> u16 {
        match self {
            Self::Left => 0x110,
            Self::Right => 0x111,
            Self::Middle => 0x112,
            Self::Side => 0x113,
            Self::Extra => 0x114,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub enabled: bool,
    pub mode: Mode,
    pub modifiers: Vec<Modifier>,
    pub trigger_button: Button,
    pub click_button: Button,
    pub interval_ms: u64,
    pub jitter_ms: u64,
    pub press_ms: u64,
    pub press_jitter_ms: u64,
    pub max_clicks: u64,
    pub max_duration_s: u64,
    pub notifications: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: Mode::Toggle,
            modifiers: vec![Modifier::Ctrl, Modifier::Shift],
            trigger_button: Button::Extra,
            click_button: Button::Left,
            interval_ms: 100,
            jitter_ms: 30,
            press_ms: 20,
            press_jitter_ms: 8,
            max_clicks: 0,
            max_duration_s: 600,
            notifications: true,
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        // message() plutôt que Display, qui recopierait la ligne fautive dans les logs.
        let cfg: Self = toml::from_str(text).map_err(|e| {
            let line = e
                .span()
                .and_then(|s| text.get(..s.start))
                .map_or(1, |before| before.matches('\n').count() + 1);
            format!("ligne {line} : {}", e.message())
        })?;
        // Obligatoire : un fichier vide ou tronqué ne doit pas activer le programme.
        let table: toml::Table = toml::from_str(text).map_err(|e| e.message().to_string())?;
        if !table.contains_key("enabled") {
            return Err("enabled est obligatoire".into());
        }
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        // O_NONBLOCK : ne pas rester bloqué si le chemin désigne un tube.
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path)
            .map_err(|e| e.to_string())?;
        let meta = file.metadata().map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() > MAX_FILE_SIZE {
            return Err("ce n'est pas un fichier de configuration valide".into());
        }
        let mut text = String::new();
        file.take(MAX_FILE_SIZE)
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        Self::parse(&text)
    }

    fn validate(&self) -> Result<(), String> {
        if self.modifiers.is_empty() {
            return Err("modifiers doit contenir au moins une touche".into());
        }
        if self.interval_ms < 10 {
            return Err("interval_ms doit valoir au moins 10".into());
        }
        if self.jitter_ms >= self.interval_ms {
            return Err("jitter_ms doit être inférieur à interval_ms".into());
        }
        if self.press_ms == 0 || self.press_jitter_ms >= self.press_ms {
            return Err("press_ms doit être supérieur à press_jitter_ms".into());
        }
        let longest_press = self.press_ms.saturating_add(self.press_jitter_ms);
        let shortest_interval = self.interval_ms - self.jitter_ms;
        if longest_press.saturating_add(MIN_GAP_MS) > shortest_interval {
            return Err(format!(
                "l'appui le plus long ({longest_press} ms) plus {MIN_GAP_MS} ms de pause \
                 ne tient pas dans l'intervalle le plus court ({shortest_interval} ms)"
            ));
        }
        if self.interval_ms > MAX_DELAY_MS {
            return Err("interval_ms ne peut pas dépasser 24 heures".into());
        }
        Ok(())
    }
}

/// Crée le fichier de configuration commenté s'il n'existe pas. Renvoie faux s'il existe déjà.
pub fn create_default(path: &Path) -> std::io::Result<bool> {
    if let Some(dir) = path.parent().filter(|d| !d.exists()) {
        fs::create_dir_all(dir)?;
        // Le service lit ce dossier sous un autre utilisateur.
        fs::set_permissions(dir, fs::Permissions::from_mode(0o755))?;
    }
    let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        Err(e) => return Err(e),
    };
    file.write_all(include_bytes!("../config.toml"))?;
    file.set_permissions(fs::Permissions::from_mode(0o644))?;
    Ok(true)
}

/// Fichier de configuration et derniers réglages valides.
pub struct ConfigFile {
    path: PathBuf,
    current: Config,
    /// Date du fichier lors du dernier passage de `poll`.
    stamp: Option<SystemTime>,
    /// Dernière erreur, pour ne l'écrire qu'une fois.
    last_error: Option<String>,
}

impl ConfigFile {
    /// Sans configuration valide au démarrage, on reste inactif jusqu'à sa correction.
    pub fn open(path: PathBuf) -> Self {
        let mut file = Self {
            stamp: modified(&path),
            path,
            current: Config {
                enabled: false,
                ..Config::default()
            },
            last_error: None,
        };
        file.read();
        file
    }

    pub fn current(&self) -> &Config {
        &self.current
    }

    /// Relit le fichier. Renvoie les réglages s'ils ont changé ;
    /// s'ils sont invalides, les précédents restent en place.
    pub fn read(&mut self) -> Option<Config> {
        match Config::load(&self.path) {
            Ok(cfg) => {
                let repaired = self.last_error.take().is_some();
                if cfg == self.current {
                    if repaired {
                        println!(
                            "configuration de nouveau valide (enabled = {})",
                            cfg.enabled
                        );
                    }
                    return None;
                }
                println!("configuration chargée (enabled = {})", cfg.enabled);
                self.current = cfg.clone();
                Some(cfg)
            }
            Err(e) => {
                if self.last_error.as_ref() != Some(&e) {
                    eprintln!(
                        "configuration refusée, réglages précédents conservés (enabled = {}) : {e}",
                        self.current.enabled
                    );
                    self.last_error = Some(e);
                }
                None
            }
        }
    }

    /// Relit le fichier s'il a été modifié depuis le dernier appel.
    pub fn poll(&mut self) -> Option<Config> {
        let stamp = modified(&self.path);
        if stamp == self.stamp || !stamp.is_some_and(is_settled) {
            return None;
        }
        self.stamp = stamp;
        self.read()
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Un fichier modifié à l'instant est peut-être encore en cours d'écriture.
fn is_settled(modified: SystemTime) -> bool {
    // Err : date dans le futur, attendre n'apporterait rien.
    modified
        .elapsed()
        .map_or(true, |age| age >= Duration::from_millis(200))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_file_keeps_last_valid_settings() {
        let dir = std::env::temp_dir().join(format!("infinityclick-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");

        // Absent : inactif.
        let mut file = ConfigFile::open(path.clone());
        assert!(!file.current().enabled);
        assert_eq!(file.poll(), None);

        // read() prend le changement tout de suite, sans attendre poll().
        fs::write(&path, "enabled = true\ninterval_ms = 500").unwrap();
        assert_eq!(file.read().unwrap().interval_ms, 500);
        assert_eq!(file.read(), None);

        // Invalide puis supprimé : réglages conservés.
        fs::write(&path, "").unwrap();
        assert_eq!(file.read(), None);
        fs::remove_file(&path).unwrap();
        assert_eq!(file.read(), None);
        assert_eq!(file.current().interval_ms, 500);

        // poll() ne relit que si la date a changé.
        fs::write(&path, "enabled = false").unwrap();
        let old = SystemTime::now() - Duration::from_secs(60);
        let handle = OpenOptions::new().write(true).open(&path).unwrap();
        handle.set_modified(old).unwrap();
        assert!(!file.poll().unwrap().enabled);
        assert_eq!(file.poll(), None);

        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn shipped_config_matches_defaults() {
        let cfg = Config::parse(include_str!("../config.toml")).unwrap();
        assert_eq!(cfg, Config::default());
    }

    #[test]
    fn rejects_invalid_configs() {
        for bad in [
            "modifiers = []",
            "interval_ms = 0",
            "jitter_ms = 100",
            "press_ms = 0",
            "press_ms = 200",
            "press_jitter_ms = 20",
            "interval_ms = 18446744073709551615",
            "intervalle = 3",
            "mode = \"autre\"",
        ] {
            let text = format!("enabled = true\n{bad}");
            assert!(Config::parse(&text).is_err(), "accepté : {bad}");
        }
    }

    #[test]
    fn recent_changes_are_not_settled() {
        let now = SystemTime::now();
        assert!(!is_settled(now));
        assert!(is_settled(now - Duration::from_secs(1)));
        assert!(is_settled(now + Duration::from_secs(3600)));
    }

    #[test]
    fn default_file_is_created_once() {
        let dir = std::env::temp_dir().join(format!("infinityclick-init-{}", std::process::id()));
        let path = dir.join("InfinityClic/config.toml");
        assert!(create_default(&path).unwrap());
        assert_eq!(Config::load(&path).unwrap(), Config::default());
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o644
        );

        fs::write(&path, "enabled = false").unwrap();
        assert!(!create_default(&path).unwrap());
        assert!(!Config::load(&path).unwrap().enabled);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn enabled_is_mandatory() {
        assert!(Config::parse("").is_err());
        assert!(Config::parse("mode = \"hold\"").is_err());
        assert!(Config::parse("enabled = true").is_ok());
    }

    #[test]
    fn longest_press_must_fit_in_shortest_interval() {
        // Intervalle le plus court : 70 ms.
        assert!(Config::parse("enabled = true\npress_ms = 57").is_ok());
        assert!(Config::parse("enabled = true\npress_ms = 58").is_err());
    }

    #[test]
    fn load_refuses_special_files() {
        assert!(Config::load(Path::new("/dev/null")).is_err());
        assert!(Config::load(Path::new("/")).is_err());
    }

    #[test]
    fn error_gives_the_line() {
        let err = Config::parse("enabled = true\nmode = \"x\"").unwrap_err();
        assert!(err.starts_with("ligne 2"), "{err}");
    }
}

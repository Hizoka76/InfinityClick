# Notifications Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Notifier le démarrage et l'arrêt des clics, avec la raison.

**Architecture:** Le moteur produit un `Status`, le service l'écrit dans `/run/infinityclick-UTILISATEUR/state`, et `infinityclick --notify`, lancé dans la session, surveille ce fichier (inotify) et appelle `notify-send`.

**Tech Stack:** Rust 1.85, serde, toml, libc (aucune nouvelle dépendance), systemd, libnotify-bin.

**Spec:** docs/superpowers/specs/2026-12-24-notifications-design.md

## Global Constraints

- Isolation du service inchangée, hormis `RuntimeDirectory`.
- Une notification en échec ne change jamais le comportement des clics.
- Messages de commit et documentation en français et en anglais, avec les mêmes informations.

## Review Focus

- `notifications = false` enregistré pendant les clics : l'arrêt est annoncé, l'état ne reste pas sur « running ».
- Service arrêté pendant les clics : arrêt annoncé sans nombre de clics.
- Programme de session lancé après un ancien arrêt : aucune notification périmée.
- Fichier d'état mal formé : ignoré, le programme continue.
- Service lancé après la session : le dossier est détecté à sa création.

### Task 1: État du moteur et réglage

**Files:** Create `src/notify.rs` ; Modify `src/engine.rs`, `src/config.rs`, `config.toml`

**Interfaces:** Produces `Status::{Running { mode, max_clicks, max_duration_s }, Stopped { reason, clicks: Option<u64> }}`, `Reason::{Click, Keys, Duration, Clicks, Device, Config, Service}`, `Engine::take_status(&mut self) -> Option<Status>`, `Config::notifications: bool` (vrai par défaut)

- [x] Tests du moteur : une raison par test, aucun état si la combinaison est annulée ou si `notifications = false`
- [x] Implémentation, `cargo test`

### Task 2: Publication et programme de session

**Files:** Modify `src/notify.rs`, `src/main.rs`

**Interfaces:** Produces `Publisher::from_env()`, `Publisher::publish(&Status)`, `transition(previous, current) -> Option<Status>`, `text(&Status, Lang) -> (title, body)`, `watch(dir: &Path) -> io::Result<()>`, option `--notify [dossier]`

- [x] Tests : aller-retour du fichier, fichier mal formé, transitions, textes français et anglais
- [x] Implémentation, `cargo test`, `cargo clippy --all-targets --locked -- -D warnings`
- [x] Essai avec un dossier temporaire et un faux `notify-send`

### Task 3: Installation, paquet et documentation

**Files:** Create `infinityclick-notify.service` ; Modify `infinityclick.service`, `install.sh`, `uninstall.sh`, `packaging/debian/{rules,control}`, pages de manuel, README et documentations

- [x] `RuntimeDirectory=infinityclick-UTILISATEUR`, `RuntimeDirectoryMode=0755`
- [x] Service utilisateur activé pour `graphical-session.target`
- [x] `shellcheck`, construction du .deb et contrôle de son contenu

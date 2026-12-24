# InfinityClick

[Français](#français) | [English](#english)

## Français

Clics automatiques à intervalle aléatoire, déclenchés par **Ctrl + Maj + bouton « suivant »** de la souris.
Fonctionne sous Wayland et X11.

Tout est détaillé dans la [documentation complète](DOCUMENTATION.md).

### Installation

Sous Ubuntu 24.04 ou plus récent et ses dérivées, avec le PPA :

```bash
sudo add-apt-repository ppa:hizo/infinityclick
sudo apt install infinityclick
infinityclick --init
sudo systemctl enable --now infinityclick@$USER
```

Ou depuis le code source :

```bash
cargo build --release --locked
sudo ./install.sh
```

Le mot de passe ne sert qu'à l'installation. Pour mettre à jour, relancer les deux commandes ;
la configuration est conservée. Pour désinstaller : `sudo ./uninstall.sh`.

### Utilisation

- Mode `toggle` : la combinaison démarre les clics une fois les touches relâchées.
  Un clic réel, ou la même combinaison, les arrête ; sinon, ils s'arrêtent au bout de 10 minutes.
  Ils se mettent en pause tant que Ctrl, Maj, Alt ou Super est enfoncé.
- Mode `hold` : les clics continuent tant que Ctrl + Maj restent enfoncés.
- Une notification annonce le démarrage et l'arrêt des clics, avec la raison de l'arrêt
  (`notifications = false` pour la désactiver).

Le clic de déclenchement et le clic d'arrêt atteignent aussi la fenêtre sous le curseur.
En mode `hold`, les applications reçoivent des Ctrl + Maj + clic.

À savoir :

- Débrancher un clavier, une souris ou une manette écoutés arrête les clics.
- Les clics continuent si l'écran se verrouille.
- Les clics d'un autre autoclicker comptent comme de vrais clics : ils arrêtent InfinityClick.

### Configuration

`~/.config/InfinityClic/config.toml`, relu juste avant chaque lancement des clics.
`enabled = false` désactive InfinityClick sans arrêter le service.

```bash
infinityclick --check          # vérifie la configuration
journalctl -u infinityclick    # messages du service (paquet : infinityclick@$USER)
```

### Sécurité

Le service tourne sous un utilisateur temporaire, seul à recevoir l'accès à `/dev/input` ; il n'a
ni réseau, ni accès aux dossiers personnels, sauf à celui de sa configuration, en lecture seule.
Il ne suit que les modificateurs et les boutons de
souris, et n'enregistre aucune frappe.

### Licence

Copyright (C) 2026 Hizoka76. Ce programme est un logiciel libre, distribué sans
aucune garantie selon les termes de la [GNU GPL version 3](LICENSE) ou, à ton choix, de toute version
ultérieure.

## English

Automatic clicks at random intervals, triggered by **Ctrl + Shift + the mouse "forward" button**.
Works on Wayland and X11.

Everything is explained in the [full documentation](DOCUMENTATION.en.md).

### Install

On Ubuntu 24.04 or later and its derivatives, with the PPA:

```bash
sudo add-apt-repository ppa:hizo/infinityclick
sudo apt install infinityclick
infinityclick --init
sudo systemctl enable --now infinityclick@$USER
```

Or from source:

```bash
cargo build --release --locked
sudo ./install.sh
```

The password is only needed to install. To update, run both commands again; your configuration is
kept. To uninstall: `sudo ./uninstall.sh`.

### Usage

- `toggle` mode: the combination starts the clicks once the keys are released.
  A real click, or the same combination, stops them; otherwise, they stop after 10 minutes.
  They pause while Ctrl, Shift, Alt or Super is held down.
- `hold` mode: the clicks continue as long as Ctrl + Shift are held down.
- A notification tells you when the clicks start and stop, with the reason they stopped
  (`notifications = false` turns it off).

The click that starts and the click that stops also reach the window under the pointer.
In `hold` mode, applications receive Ctrl + Shift + clicks.

Good to know:

- Unplugging a keyboard, mouse or gamepad that InfinityClick listens to stops the clicks.
- The clicks continue if the screen locks.
- Clicks from another autoclicker count as real clicks: they stop InfinityClick.

### Settings

`~/.config/InfinityClic/config.toml`, read again just before the clicks start, every time.
`enabled = false` turns InfinityClick off without stopping the service.

```bash
infinityclick --check          # check the configuration
journalctl -u infinityclick    # service messages, in French (package: infinityclick@$USER)
```

### Security

The service runs as a temporary user, the only one given access to `/dev/input`. It has no network
and no access to home folders, except its configuration folder, which is read-only. It only keeps
track of modifiers and mouse buttons, and records no keystrokes.

### License

Copyright (C) 2026 Hizoka76. This program is free software, distributed without any warranty under
the terms of the [GNU GPL version 3](LICENSE) or, at your option, any later version.

# InfinityClick

Clics automatiques à intervalle aléatoire, déclenchés par **Ctrl + Maj + bouton « suivant »** de la souris.
Fonctionne sous Wayland et X11.

Tout est détaillé dans la [documentation complète](DOCUMENTATION.md)
([English version](DOCUMENTATION.en.md)).

## Installation

```bash
cargo build --release --locked
sudo ./install.sh
```

Le mot de passe ne sert qu'à l'installation. Pour mettre à jour, relancer les deux commandes ;
la configuration est conservée. Pour désinstaller : `sudo ./uninstall.sh`.

## Utilisation

- Mode `toggle` : la combinaison démarre les clics une fois les touches relâchées.
  Un clic réel, ou la même combinaison, les arrête ; sinon, ils s'arrêtent au bout de 10 minutes.
  Ils se mettent en pause tant que Ctrl, Maj, Alt ou Super est enfoncé.
- Mode `hold` : les clics continuent tant que Ctrl + Maj restent enfoncés.

Le clic de déclenchement et le clic d'arrêt atteignent aussi la fenêtre sous le curseur.
En mode `hold`, les applications reçoivent des Ctrl + Maj + clic.

À savoir :

- Débrancher un clavier, une souris ou une manette écoutés arrête les clics.
- Les clics continuent si l'écran se verrouille.
- Les clics d'un autre autoclicker comptent comme de vrais clics : ils arrêtent InfinityClick.

## Configuration

`~/.config/InfinityClic/config.toml`, relu juste avant chaque lancement des clics.
`enabled = false` désactive InfinityClick sans arrêter le service.

```bash
infinityclick --check          # vérifie la configuration
journalctl -u infinityclick    # messages du service
```

## Sécurité

Le service tourne sous un utilisateur temporaire, seul à recevoir l'accès à `/dev/input` ; il n'a
ni réseau, ni accès aux dossiers personnels, sauf à celui de sa configuration, en lecture seule.
Il ne suit que les modificateurs et les boutons de
souris, et n'enregistre aucune frappe.

## Licence

Copyright (C) 2026 Hizoka76. Distribué sous licence [GNU GPL version 3](LICENSE).

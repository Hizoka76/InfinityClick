# Documentation d'InfinityClick

[English version](DOCUMENTATION.en.md)

InfinityClick envoie des clics automatiques à intervalle aléatoire. On le déclenche avec
**Ctrl + Maj + bouton « suivant »** de la souris (un des boutons latéraux). Il tourne en arrière-plan, sans fenêtre, sous Wayland comme sous X11.

- [Installation](#installation)
- [Utilisation](#utilisation)
- [Configuration](#configuration)
- [Exemples](#exemples)
- [Commandes utiles](#commandes-utiles)
- [Dépannage](#dépannage)
- [Sécurité](#sécurité)
- [Fonctionnement interne](#fonctionnement-interne)

## Installation

### Avec le paquet

Sous Ubuntu 24.04 ou plus récent et ses dérivées, avec le PPA :

```bash
sudo add-apt-repository ppa:hizo/infinityclick
sudo apt install infinityclick
infinityclick --init
sudo systemctl enable --now infinityclick@$USER
```

`infinityclick --init` crée `~/.config/InfinityClic/config.toml` s'il n'existe pas. La dernière
commande lance le service pour ton utilisateur, puis à chaque démarrage du PC.

Les [notifications](#notifications) commencent à la prochaine ouverture de session. Pour les avoir tout
de suite : `systemctl --user daemon-reload && systemctl --user start infinityclick-notify`.

- **Nom du service** : `infinityclick@$USER`, à utiliser dans toutes les commandes de cette
  documentation à la place de `infinityclick`.
- **Un seul utilisateur** : n'activer le service que pour un compte, sinon chaque combinaison
  serait traitée plusieurs fois.
- **Dossier personnel** : il doit être dans `/home` et porter le nom de l'utilisateur.
- **Version installée avec `install.sh`** : la désinstaller d'abord avec `sudo ./uninstall.sh`. La
  configuration est conservée.
- **Désinstaller** : `sudo apt remove infinityclick`.

### Depuis le code source

Il faut Rust (`cargo`), systemd, et les groupes `input` et `uinputg`. Le groupe `uinputg` doit
avoir accès à `/dev/uinput`, ce que fait cette règle udev :

```
KERNEL=="uinput", GROUP="uinputg", MODE="0660", OPTIONS+="static_node=uinput"
```

Compiler, puis installer :

```bash
cargo build --release --locked
sudo ./install.sh
```

| Fichier installé | Propriétaire |
|---|---|
| `/usr/local/bin/infinityclick` | root |
| `/etc/systemd/system/infinityclick.service` | root |
| `/etc/systemd/user/infinityclick-notify.service` | root |
| `~/.config/InfinityClic/config.toml` | ton utilisateur |

Le service démarre aussitôt, puis à chaque démarrage du PC.

**Mettre à jour :** relancer les deux mêmes commandes. La configuration est conservée.
Celle des anciennes versions, `/etc/infinityclick/config.toml`, est copiée au nouvel endroit s'il est
vide ; `/etc/infinityclick` peut ensuite être supprimé.

**Désinstaller :** `sudo ./uninstall.sh`. La configuration reste dans
`~/.config/InfinityClic`.

## Utilisation

### Mode `toggle` (par défaut)

1. Placer le curseur au bon endroit.
2. Faire Ctrl + Maj + bouton « suivant », puis tout relâcher : les clics commencent.
3. Pour arrêter, cliquer avec n'importe quel bouton, ou refaire la combinaison. Sans cela, les clics
   s'arrêtent au bout de 10 minutes (`max_duration_s`).

Les clics se mettent en pause tant que Ctrl, Maj, Alt ou Super est enfoncé, puis reprennent.

### Mode `hold`

1. Maintenir Ctrl + Maj et appuyer sur le bouton « suivant » : les clics commencent au relâchement du bouton.
2. Relâcher Ctrl ou Maj, ou cliquer, pour arrêter.

Les applications reçoivent alors des Ctrl + Maj + clic, qui peuvent avoir un effet différent
d'un clic simple.

### Notifications

Une notification s'affiche quand les clics démarrent, avec la façon de les arrêter, et une autre quand
ils s'arrêtent, avec la raison et le nombre de clics. Elle disparaît vite et remplace la précédente.
Les pauses ne sont pas annoncées. Le texte est en français si la session est en français, en anglais
sinon.

`notifications = false` les désactive.

### À savoir

- Les clics suivent le curseur : ils tombent là où il se trouve.
- Le clic de déclenchement et le clic d'arrêt atteignent aussi la fenêtre sous le curseur.
  Le bouton « précédent » (`"side"`) pourrait par exemple faire reculer une page web.
- `trigger_button = "left"` est possible, mais Ctrl + Maj + clic gauche sert déjà dans certaines
  applications : les clics pourraient partir sans qu'on le veuille.
- Seuls les modificateurs choisis doivent être enfoncés : avec les réglages par défaut,
  Ctrl + Alt + Maj + clic ne déclenche rien.
- Débrancher un clavier, une souris ou une manette écoutés arrête les clics.
- Les clics continuent si l'écran se verrouille, et peuvent valider une fenêtre qui s'ouvre sous le
  curseur.
- Les clics d'un autre autoclicker comptent comme de vrais clics : ils arrêtent InfinityClick.

## Configuration

Le fichier est `~/.config/InfinityClic/config.toml`. Il se modifie sans `sudo` et il est relu :

- **juste avant chaque lancement des clics** : la combinaison utilise toujours les réglages
  enregistrés ;
- une à deux secondes après un enregistrement : si un réglage a changé, les clics en cours
  s'arrêtent. `enabled = false` permet donc aussi d'arrêter les clics.

| Réglage | Défaut | Rôle |
|---|---|---|
| `enabled` | obligatoire | `false` : la combinaison est ignorée, le service reste lancé |
| `mode` | `"toggle"` | `"toggle"` ou `"hold"` |
| `modifiers` | `["ctrl", "shift"]` | Au moins un parmi `"ctrl"`, `"shift"`, `"alt"`, `"super"` |
| `trigger_button` | `"extra"` | Bouton qui déclenche : `"left"`, `"right"`, `"middle"`, `"side"`, `"extra"` |
| `click_button` | `"left"` | Bouton des clics automatiques (mêmes valeurs) |
| `interval_ms` | `100` | Temps moyen entre deux clics, de 10 ms à 24 h |
| `jitter_ms` | `30` | Variation aléatoire de l'intervalle, en plus ou en moins |
| `press_ms` | `20` | Durée moyenne d'appui |
| `press_jitter_ms` | `8` | Variation aléatoire de la durée d'appui |
| `max_clicks` | `0` | Arrêt après ce nombre de clics (0 = jamais) |
| `max_duration_s` | `600` | Arrêt après cette durée en secondes, pauses comprises (0 = jamais) |
| `notifications` | `true` | Notification au démarrage et à l'arrêt des clics |

`"side"` et `"extra"` sont en général les boutons latéraux « précédent » et « suivant » de la souris.

### Le hasard

À chaque clic, un nouveau délai est tiré entre `interval_ms - jitter_ms` et
`interval_ms + jitter_ms`. Avec 100 et 30, il est donc compris entre 70 et 130 ms, soit environ
10 clics par seconde. La durée d'appui est tirée de la même façon.

### La durée d'appui

Un clic se fait en deux temps : le bouton s'enfonce, puis il remonte. `press_ms` est la durée entre
les deux, alors que `interval_ms` est le temps entre deux clics.

```
appui   relâché                      appui   relâché
  |--20 ms--|                          |--20 ms--|
  |------------- 100 ms ---------------|
```

- **Trop court**, l'appui peut échapper aux applications qui ne regardent la souris que de temps en
  temps, surtout des jeux (toutes les 16 ms environ à 60 images par seconde).
- **Trop long**, il peut être pris pour un maintien ou un glisser.

`press_jitter_ms` évite une durée trop régulière : avec 20 et 8, chaque appui dure entre 12 et 28 ms.

Les valeurs par défaut conviennent en général. On peut les changer dans deux cas :

- des clics ne sont pas pris en compte : monter `press_ms` à 40 ou 50 ;
- on veut des clics très rapides : baisser `press_ms` et `press_jitter_ms` pour que l'appui tienne
  dans l'intervalle.

Le bouton doit en effet être remonté avant le clic suivant. Avec les réglages par défaut, l'appui le
plus long, plus 5 ms de pause, fait 20 + 8 + 5 = 33 ms. L'intervalle le plus court est de
100 - 30 = 70 ms : l'appui tient dedans.

### Valeurs refusées

- `jitter_ms` doit être inférieur à `interval_ms`, et `press_jitter_ms` à `press_ms`.
- L'appui le plus long, plus 5 ms, doit tenir dans l'intervalle le plus court :
  `press_ms + press_jitter_ms + 5 ≤ interval_ms - jitter_ms`.
- Un réglage inconnu ou mal écrit fait refuser tout le fichier.

Quand le fichier est refusé ou absent, les derniers réglages valides restent en place et l'erreur va
dans les messages du service. S'il est déjà invalide au démarrage du service, InfinityClick reste
inactif jusqu'à sa correction.

## Exemples

Chaque exemple est un fichier complet : les réglages absents prennent leur valeur par défaut.

Clics rapides, environ 25 par seconde :

```toml
enabled = true
interval_ms = 40
jitter_ms = 10
press_ms = 15
press_jitter_ms = 5
```

Un clic toutes les 5 secondes environ, pendant 30 minutes au plus :

```toml
enabled = true
interval_ms = 5000
jitter_ms = 1500
press_ms = 80
press_jitter_ms = 30
max_duration_s = 1800
```

Maintien de Ctrl + Alt, déclenché par le bouton « précédent » :

```toml
enabled = true
mode = "hold"
modifiers = ["ctrl", "alt"]
trigger_button = "side"
```

Exactement 50 clics droits :

```toml
enabled = true
click_button = "right"
max_clicks = 50
```

## Commandes utiles

```bash
infinityclick --check                   # vérifie la configuration installée
infinityclick --check mon-fichier.toml  # vérifie un autre fichier
systemctl status infinityclick          # état du service
journalctl -u infinityclick -n 30       # derniers messages
journalctl -u infinityclick -f          # messages en direct
sudo systemctl stop infinityclick       # arrête jusqu'au prochain démarrage
sudo systemctl start infinityclick      # relance
sudo systemctl disable --now infinityclick  # arrête et ne démarre plus avec le PC
```

## Dépannage

**La combinaison ne fait rien**

1. `systemctl status infinityclick` doit afficher `active (running)`.
2. `infinityclick --check` doit afficher `enabled: true` et aucune erreur.
3. Les messages du service doivent contenir une ligne `écoute de …` pour la souris et pour le
   clavier.
4. Le bouton « suivant » n'est peut-être pas reconnu comme tel : essayer `trigger_button = "side"`.
5. En mode `toggle`, il faut relâcher toutes les touches pour que les clics commencent.

**Les clics s'arrêtent tout seuls**

Par défaut, ils s'arrêtent au bout de 10 minutes. Vérifier `max_duration_s` et `max_clicks`, puis fermer les autres autoclickers. La déconnexion d'un
périphérique et un changement de réglage arrêtent aussi les clics.

**Aucune notification ne s'affiche**

- `infinityclick --check` doit afficher `notifications: true`.
- `systemctl --user status infinityclick-notify` doit afficher `active (running)`. Sinon :
  `systemctl --user start infinityclick-notify`. Certains bureaux ne le lancent pas eux-mêmes :
  ajouter `infinityclick --notify` aux programmes lancés avec la session.
- Vérifier que le mode « Ne pas déranger » du bureau est désactivé et que `notify-send` est installé.

**Un changement de configuration est ignoré**

- Le fichier a sans doute été refusé : `infinityclick --check` donne la raison.
- Si `--check` ne signale rien, le service n'a peut-être pas le droit de le lire :
  `chmod 755 ~/.config/InfinityClic` puis `chmod 644 ~/.config/InfinityClic/config.toml`.
- Si le dossier `InfinityClic` a été supprimé, déplacé ou remplacé par un lien, le remettre en place
  puis lancer `sudo systemctl restart infinityclick`. Le fichier lui-même ne doit pas être un lien
  vers un autre dossier personnel, que le service ne voit pas.

**Messages du service**

| Message | Signification |
|---|---|
| `écoute de /dev/input/eventN (…)` | Périphérique pris en compte |
| `lecture impossible : … Permission denied` | Le service n'a pas accès à ce périphérique |
| `notification impossible : …` | L'état n'a pas pu être écrit dans `/run` ; les clics fonctionnent quand même |
| `erreur : /dev/uinput : …` | Souris virtuelle impossible à créer : vérifier le groupe `uinputg` |
| `configuration chargée (enabled = …)` | Nouveaux réglages acceptés |
| `configuration de nouveau valide (enabled = …)` | Fichier corrigé, réglages inchangés |
| `configuration refusée, réglages précédents conservés (enabled = …)` | Fichier absent ou invalide. Avec `enabled = false`, InfinityClick est inactif |

## Sécurité

Lire `/dev/input` permet de voir tout ce qui est tapé au clavier. Cet accès n'est donc donné qu'au
service, jamais à ton utilisateur : il ne faut pas t'ajouter au groupe `input`.

- Le service tourne sous un utilisateur temporaire sans privilèges, créé par systemd.
- Il n'a ni réseau, ni droit d'écriture sur le système, sauf dans son dossier
  `/run/infinityclick-UTILISATEUR`. Il y note seulement si les clics tournent, leurs limites, leur
  nombre et la raison de l'arrêt. Un programme séparé, sans accès au clavier, lit ce fichier dans ta
  session pour afficher les notifications.
- Les dossiers personnels lui sont masqués, sauf `~/.config/InfinityClic`, en lecture seule.
- Le programme ne retient que les modificateurs et les boutons de souris. Il ignore les autres
  touches et n'enregistre aucune frappe.
- Le binaire appartient à root : les programmes de ta session ne peuvent pas le remplacer.

La configuration, elle, est modifiable par tous les programmes de ta session. Ils peuvent donc
changer les réglages, mais pas lire le clavier par ce biais.

## Fonctionnement interne

```
/dev/input/event*  →  main.rs  →  engine.rs  →  main.rs  →  /dev/uinput
 clavier, souris       lecture     décisions     envoi       souris virtuelle
```

| Fichier | Contenu |
|---|---|
| `src/config.rs` | Lecture, validation et relecture de la configuration |
| `src/engine.rs` | Machine à états qui décide quand cliquer, sans accès au matériel |
| `src/notify.rs` | Écriture de l'état des clics et affichage des notifications (`--notify`) |
| `src/main.rs` | Boucle principale, périphériques, souris virtuelle |
| `infinityclick.service` | Modèle du service systemd, complété par `install.sh` |
| `infinityclick-notify.service` | Service de la session, qui affiche les notifications |

Le moteur a trois états :

- **Idle** : attend la combinaison.
- **Armed** : combinaison reçue, attend que les touches soient relâchées.
- **Running** : clique jusqu'à un arrêt ou une limite.

La boucle principale dort jusqu'au prochain événement ou au prochain clic. Une fois par seconde, elle
cherche les nouveaux périphériques et les changements de configuration. Elle relit aussi la
configuration à chaque clic fait avec un modificateur enfoncé, avant de décider s'il déclenche. Elle ignore sa propre souris
virtuelle, pour que ses clics ne l'arrêtent pas.

### Développement

```bash
cargo test                 # tests de la logique et de la configuration
cargo test -- --ignored    # crée la souris virtuelle, sans cliquer (accès à /dev/uinput requis)
cargo clippy --all-targets
cargo fmt
packaging/build-deb.sh           # paquet .deb pour Ubuntu 24.04, dans dist/
packaging/build-deb.sh --source  # paquets sources pour le PPA, non signés
```

## Licence

[GNU GPL version 3](LICENSE) ou toute version ultérieure.

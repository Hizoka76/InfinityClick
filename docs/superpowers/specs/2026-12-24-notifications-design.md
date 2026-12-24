# Notifications de démarrage et d'arrêt des clics

## Pourquoi

Éviter les erreurs et rappeler ce qui se passe : on doit savoir que des clics automatiques
tournent, comment les arrêter, et pourquoi ils se sont arrêtés.

## Ce que l'on voit

Au démarrage réel des clics (en mode `toggle`, au relâchement des touches) :

    InfinityClick : clics démarrés
    Un clic de souris les arrête. Arrêt automatique dans 10 min.

En mode `hold`, le texte dit de relâcher les touches. Les limites (`max_duration_s`, `max_clicks`)
ne sont citées que si elles sont actives.

À l'arrêt, la raison et le nombre de clics :

    InfinityClick : clics arrêtés
    Durée maximale atteinte (5 988 clics).

Raisons : clic réel, touches relâchées (`hold`), durée maximale, nombre de clics atteint,
périphérique débranché, réglages modifiés, service arrêté.

- Bulle brève, sans bouton ; chaque notification remplace la précédente.
- Pas de notification pour les pauses, ni pour une combinaison annulée avant le premier démarrage.
- Français si la session est en français, anglais sinon.
- Nouveau réglage `notifications = true`, `false` pour désactiver. Les fichiers de configuration
  existants restent valables et ont donc les notifications.

## Approches

1. **Fichier d'état lu par un programme de la session : choisi.** Le service reste isolé.
   Coût : un second processus léger.
2. Journal système : presque rien à changer, mais tous les comptes n'ont pas le droit de le lire.
3. Notification envoyée par le service : un seul processus, mais il faudrait ouvrir la session et
   des droits élevés à un programme qui lit le clavier.

## Fonctionnement

- `engine.rs` indique les démarrages et les arrêts, avec la raison et le nombre de clics.
- Le service écrit l'état dans `/run/infinityclick-UTILISATEUR/state` (dossier créé et supprimé par
  systemd, `RuntimeDirectory`). Écriture atomique, lisible par la session. Le fichier ne contient
  que l'état, la raison, le nombre de clics et les limites, rien sur le clavier.
- Une erreur d'écriture est signalée dans le journal, mais n'empêche ni ne retarde un arrêt.
- `infinityclick --notify`, lancé dans la session, surveille cet état sans consommer au repos et
  appelle `notify-send`. Si le dossier disparaît pendant les clics, il annonce l'arrêt du service.
- Il démarre avec la session graphique par un service utilisateur `infinityclick-notify.service`,
  installé par le paquet et par `install.sh`, retiré par `uninstall.sh`.
- Le paquet dépend de `libnotify-bin`.

## Contraintes

- Aucun assouplissement de l'isolation du service, hormis ce dossier dans `/run`.
- Une notification absente ou en échec ne change jamais le comportement des clics.

## Vérification

- Tests automatiques : chaque raison d'arrêt, textes dans les deux langues, état mal formé ignoré,
  ancienne configuration acceptée.
- Essai réel sous KDE Wayland, avec `install.sh` puis avec le paquet.

## Hors périmètre

Icône dans la zone de notification, son, notification permanente, publication d'une nouvelle
version (à décider ensuite).

La documentation est mise à jour dans les deux langues, avec les mêmes informations.

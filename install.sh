#!/bin/bash
# Installe ou met à jour InfinityClick.
#   cargo build --release --locked && sudo ./install.sh
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

if [[ $EUID -ne 0 || -z ${SUDO_USER:-} || $SUDO_USER == root ]]; then
    echo "À lancer depuis ton compte avec : sudo ./install.sh" >&2
    exit 1
fi
if [[ ! -x target/release/infinityclick ]]; then
    echo "Compile d'abord, sans sudo : cargo build --release --locked" >&2
    exit 1
fi
if [[ -n $(find src -name '*.rs' -newer target/release/infinityclick) ]]; then
    echo "Le code a changé depuis la compilation. Relance, sans sudo : cargo build --release --locked" >&2
    exit 1
fi
for group in input uinputg; do
    if ! getent group "$group" >/dev/null; then
        echo "Le groupe « $group » n'existe pas." >&2
        exit 1
    fi
done

home=$(getent passwd "$SUDO_USER" | cut -d: -f6)
config_dir=$home/.config/InfinityClic
config=$config_dir/config.toml
old_config=/etc/infinityclick/config.toml
# Ce chemin est inséré dans le fichier du service.
if [[ ! $config_dir =~ ^/[A-Za-z0-9_./-]+$ ]]; then
    echo "Chemin non pris en charge : $config_dir" >&2
    exit 1
fi

# Ce nom aussi.
if [[ ! $SUDO_USER =~ ^[A-Za-z0-9_][A-Za-z0-9_.-]*$ ]]; then
    echo "Nom d'utilisateur non pris en charge : $SUDO_USER" >&2
    exit 1
fi

# Tout ce qui touche au dossier personnel est fait par l'utilisateur, pas par root.
as_user() { runuser -u "$SUDO_USER" -- "$@"; }

as_user install -d -m 755 "$config_dir"
if as_user test -e "$config"; then
    echo "Configuration existante conservée : $config"
elif [[ -f $old_config ]]; then
    as_user install -m 644 "$old_config" "$config"
    echo "Ancienne configuration copiée dans $config"
    echo "$old_config ne sert plus, tu peux supprimer /etc/infinityclick."
else
    as_user install -m 644 config.toml "$config"
    echo "Configuration créée : $config"
fi

install -o root -g root -m 755 target/release/infinityclick /usr/local/bin/infinityclick
sed -e "s|@CONFIG_DIR@|$config_dir|g" -e "s|@USER@|$SUDO_USER|g" infinityclick.service |
    install -o root -g root -m 644 /dev/stdin /etc/systemd/system/infinityclick.service
install -D -o root -g root -m 644 infinityclick-notify.service /etc/systemd/user/infinityclick-notify.service

systemctl daemon-reload
systemctl enable infinityclick.service
systemctl restart infinityclick.service

# Notifications : à chaque ouverture de session, et tout de suite si possible.
systemctl --global enable infinityclick-notify.service
if ! { systemctl --user --machine="$SUDO_USER@" daemon-reload &&
    systemctl --user --machine="$SUDO_USER@" restart infinityclick-notify.service; }; then
    echo "Les notifications commenceront à la prochaine ouverture de session." >&2
fi
sleep 1
systemctl --no-pager --lines=20 status infinityclick.service

# Le service est isolé : on vérifie qu'il lit bien la configuration.
invocation=$(systemctl show -P InvocationID infinityclick.service)
if journalctl -q _SYSTEMD_INVOCATION_ID="$invocation" -o cat | grep -F "configuration refusée"; then
    echo "Le service tourne, mais ne peut pas utiliser $config." >&2
    exit 1
fi

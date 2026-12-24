#!/bin/bash
# Désinstalle InfinityClick : sudo ./uninstall.sh
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
    echo "À lancer avec : sudo ./uninstall.sh" >&2
    exit 1
fi

systemctl disable --now infinityclick.service || true
systemctl --global disable infinityclick-notify.service || true
if [[ -n ${SUDO_USER:-} && $SUDO_USER != root ]]; then
    systemctl --user --machine="$SUDO_USER@" stop infinityclick-notify.service || true
fi
rm -f /etc/systemd/system/infinityclick.service /etc/systemd/user/infinityclick-notify.service \
    /usr/local/bin/infinityclick
systemctl daemon-reload
echo "InfinityClick est désinstallé. Configuration conservée dans ~/.config/InfinityClic."

#!/bin/bash
# Désinstalle InfinityClick : sudo ./uninstall.sh
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
    echo "À lancer avec : sudo ./uninstall.sh" >&2
    exit 1
fi

systemctl disable --now infinityclick.service || true
rm -f /etc/systemd/system/infinityclick.service /usr/local/bin/infinityclick
systemctl daemon-reload
echo "InfinityClick est désinstallé. Configuration conservée dans ~/.config/InfinityClic."

#!/bin/sh
# Install Telly Games on the box: games/install.sh root@<box-ip>
set -eu
box=${1:?usage: games/install.sh root@<box-ip>}
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -r script.telly.games "$work/"
rm -rf "$work"/script.telly.games/__pycache__
qrencode -s 10 -m 2 --foreground 3b2f4a -o "$work/script.telly.games/resources/skins/Default/media/qr.png" "http://${box#*@}:8766/"
# Built next to the old copy, then swapped in.
tar -C "$work" -cf - script.telly.games | ssh "$box" 'set -e
    new=/storage/telly/games.new; rm -rf "$new"; mkdir -p "$new"; tar -C "$new" -xf -
    rm -rf /storage/.kodi/addons/script.telly.games; mv "$new/script.telly.games" /storage/.kodi/addons/; rmdir "$new"
    kodi-send --action=UpdateLocalAddons >/dev/null; sleep 4
    (echo "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"Addons.SetAddonEnabled\",\"params\":{\"addonid\":\"script.telly.games\",\"enabled\":true}}"; sleep 2) | nc 127.0.0.1 9090'
echo

#!/bin/sh
# The Telly skin for Kodi.
#   skin/skin.sh root@<box-ip> install <confluence checkout> <kodi-TexturePacker>   build and copy, no switch
#   skin/skin.sh root@<box-ip> telly        switch to it
#   skin/skin.sh root@<box-ip> confluence   switch back
set -eu
usage() { sed -n '2,5p' "$0" >&2; exit 1; }
[ $# -ge 2 ] || usage
box=$1
case $2 in
install)
    [ $# -eq 4 ] || usage
    confluence=$(realpath "$3") packer=$(realpath "$4")
    cd "$(dirname "$0")"
    out=out/skin.telly
    ./build.py "$confluence" "$packer" "$out" "http://${box#*@}:8765/"
    # Built next to the old copy, then swapped in.
    tar -C out -cf - skin.telly | ssh "$box" 'set -e
        new=/storage/telly/skin.new; rm -rf "$new"; mkdir -p "$new"; tar -C "$new" -xf -
        rm -rf /storage/.kodi/addons/skin.telly; mv "$new/skin.telly" /storage/.kodi/addons/; rmdir "$new"
        kodi-send --action=UpdateLocalAddons >/dev/null; sleep 4
        (echo "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"Addons.SetAddonEnabled\",\"params\":{\"addonid\":\"skin.telly\",\"enabled\":true}}"; sleep 2) | nc 127.0.0.1 9090'
    echo ;;
telly | confluence)
    ssh "$box" 'sh -s' "skin.$2" <<'REMOTE'
set -eu
settings=/storage/.kodi/userdata/guisettings.xml
[ -d "/storage/.kodi/addons/$1" ] || { echo "$1 is not installed" >&2; exit 1; }
playing=$( (echo '{"jsonrpc":"2.0","id":1,"method":"Player.GetActivePlayers"}'; sleep 2) | nc 127.0.0.1 9090)
case $playing in
*'"result":[]'*) ;;
*) echo "Something is playing (or Kodi did not answer). Try again later." >&2; exit 1 ;;
esac
# Kodi writes its settings when it stops, so it has to be down while they change.
systemctl stop kodi
cp -p "$settings" /storage/telly/guisettings.xml.bak
sed -i "s|\(<setting id=\"lookandfeel.skin\"\)[^>]*>[^<]*<|\1>$1<|" "$settings"
systemctl start kodi
grep '"lookandfeel.skin"' "$settings"
REMOTE
    ;;
*) usage ;;
esac

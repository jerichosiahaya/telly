#!/bin/sh
# Build Telly and install it on the box: server/deploy/install.sh root@<box-ip>
set -eu
box=${1:?usage: server/deploy/install.sh root@<box-ip>}
cd "$(dirname "$0")/.."
cargo build --release --target aarch64-unknown-linux-musl
ssh "$box" 'mkdir -p /storage/telly /storage/.config/system.d'
scp target/aarch64-unknown-linux-musl/release/telly "$box:/storage/telly/telly.new"
scp deploy/telly.service "$box:/storage/telly/telly.service.new"
ssh "$box" 'sh -s' <<'REMOTE'
set -eu
/storage/telly/telly.new --version
unit=/storage/.config/system.d/telly.service
# Keep the previous binary and unit so an upgrade can be undone.
[ ! -e /storage/telly/telly ] || cp -p /storage/telly/telly /storage/telly/telly.bak
[ ! -e "$unit" ] || cp -p "$unit" /storage/telly/telly.service.bak
mv /storage/telly/telly.new /storage/telly/telly
mv /storage/telly/telly.service.new "$unit"
config=/storage/.config/telly.toml
if [ ! -e "$config" ]; then
    (umask 077; printf 'token = "%s"\n' "$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')" > "$config")
fi
if ! grep -q '^relay_key' "$config"; then
    cp -p "$config" /storage/telly/telly.toml.bak
    # Filled in by hand. Empty means spoken text is searched as it is.
    printf 'relay_url = "https://100milionseek.top/v1"\nrelay_key = ""\n' >> "$config"
fi
# Filled in by hand. Empty hides your own playlists, likes and subscriptions.
grep -q '^composio_key' "$config" || printf 'composio_key = ""\n' >> "$config"
systemctl daemon-reload
systemctl enable telly.service
systemctl restart telly.service
sleep 3
systemctl is-active telly.service
curl -sS --max-time 15 http://127.0.0.1:8765/healthz
REMOTE

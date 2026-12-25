# Telly

Share a YouTube link from your phone and the TV plays it. A small Rust daemon on a LibreELEC box
(aarch64) takes the link over the LAN and tells Kodi to play it through the YouTube add-on.

    cargo test
    deploy/install.sh root@<box-ip>        # build, copy, enable, health check

Needs on the box: `plugin.video.youtube` set up, and Kodi's "allow remote control from applications
on this system" (port 9090). Phone setup: [docs/http-shortcuts.md](docs/http-shortcuts.md).

Web page: open `http://<box-ip>:8765/`, paste a link, press Play on TV. No token, so **anyone on your
home network can use it**. Requests from other websites are refused.

API: `POST /api/send` with `Authorization: Bearer <token>`, body `{"text": "..."}` or the shared text itself.
`GET /healthz` and the web page need no token. Port 8765, LAN addresses only. Plain HTTP, so the token is visible to
anyone who can sniff your network.

Undo on the box: `systemctl disable --now telly; rm -r /storage/telly /storage/.config/telly.toml /storage/.config/system.d/telly.service`

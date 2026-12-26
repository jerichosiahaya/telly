# The server and web page

One Rust program that runs on the box. It serves the web page, takes requests from phones, and tells Kodi what to do.

## How it works

1. A phone opens `http://<box-ip>:8765/`. The page is a single HTML file built into the program.
2. A tap sends a small JSON request back to the server.
3. The server talks to Kodi over its local JSON-RPC port (`127.0.0.1:9090`), and Kodi's YouTube add-on plays the video.

Calls to the internet (YouTube search, the AI relay, Composio) go through the box's own `curl`. Keys are passed to
it on standard input, so they never show in the process list, the page or the logs.

| Path | What's there |
|---|---|
| `web/index.html` | The whole page: HTML, CSS and JavaScript, no frameworks |
| `web/icon.svg` | The mascot |
| `crates/telly/src/main.rs` | Settings, routes, security checks, playback |
| `crates/telly/src/chat.rs` | The chat: its instructions and the tools the AI may call |
| `crates/telly/src/search.rs` | YouTube search |
| `crates/telly/src/mine.rs` | Your own playlists, likes and subscriptions, through Composio |
| `crates/telly/src/trivia.rs` | Questions for the [quiz games](../games/README.md), written ahead of time |
| `crates/telly/src/say.rs` | One-sentence voice endpoint, and the shared relay call |
| `crates/kodi/` | The Kodi JSON-RPC client |
| `crates/resolver/` | Finds the YouTube video in whatever text was shared |
| `deploy/` | Installer, systemd unit, example settings |

## Build and install

You need Rust with the `aarch64-unknown-linux-musl` target. The linker comes with Rust, so no cross compiler is needed.

```sh
rustup target add aarch64-unknown-linux-musl
server/deploy/install.sh root@<box-ip>
```

Run it again to upgrade. The previous program is kept as `/storage/telly/telly.bak`.

To remove Telly from the box:

```sh
systemctl disable --now telly
rm -r /storage/telly /storage/.config/telly.toml /storage/.config/system.d/telly.service
```

## Settings

They live on the box in `/storage/.config/telly.toml` ([example](deploy/telly.example.toml)). After a change, run
`systemctl restart telly`.

| Setting | Default | Meaning |
|---|---|---|
| `token` | made at install | Password for `/api/send`, at least 32 characters |
| `bind` | `0.0.0.0:8765` | Address and port to listen on |
| `kodi` | `127.0.0.1:9090` | Kodi's JSON-RPC address |
| `youtube_settings` | the add-on's `settings.xml` | Where the YouTube API key is read from |
| `relay_url`, `relay_key`, `relay_model` | key empty | The AI for the chat |
| `composio_key` | empty | Your own YouTube lists |
| `trivia_file` | `/storage/telly/trivia.json` | Where trivia questions wait. Emoji puzzles go next to it, with `.emoji` added |

### Chat (optional)

Any OpenAI-compatible endpoint that supports tool calls works. Set `relay_url`, `relay_key` and, if needed,
`relay_model`. Without a key, search, the remote and link sharing still work.

### Your own YouTube (optional)

Connect your YouTube account in [Composio](https://composio.dev) and set `composio_key` to your consumer key. A
**Mine** tab appears. Telly only reads. Each list shows its first 25 to 50 entries. Anyone on your Wi-Fi who opens
the page can then see these lists; their names are not sent to the AI relay.

## API

| Request | Body | Notes |
|---|---|---|
| `POST /api/send` | `{"text": "..."}` or the shared text itself | Needs `Authorization: Bearer <token>`. For phone shortcuts and scripts |
| `GET /healthz` | | `ok` if Kodi answers |
| `POST /web/send` | `{"text": "<link>"}` | Play a link |
| `POST /web/search` | `{"q": "..."}` | List of videos |
| `POST /web/chat` | `{"messages": [...]}` or `{"pick": "..."}` | One chat turn |
| `POST /web/control` | `{"action": "pause"}` | Remote buttons: see `CONTROLS` in `chat.rs` and `KEYS` in `main.rs` |
| `POST /web/type` | `{"text": "..."}` | Fills in the keyboard open on the TV and confirms it. Never logged |
| `POST /web/mine` | `{"from": "playlists"}` | Your lists. Add `id` to open one, `"play": true` to play it |
| `POST /web/trivia` | `{}` or `{"kind": "emoji"}` | Up to 10 questions or emoji puzzles, each given out once |

The `/web/` requests need no token. They only accept home addresses and `Content-Type: application/json`, which
keeps other websites from driving your TV.

## Change something

- **The look or wording of the page:** edit `web/index.html`, then run the installer.
- **A new remote button:** add a line to `KEYS` in `main.rs` with a Kodi `Input.*` method, and a button with the same
  `data-do` name in `index.html`.
- **How the chat behaves:** edit `PROMPT` in `chat.rs`.

```sh
cd server
cargo test
cargo clippy --all-targets -- -D warnings
```

The tests use a pretend Kodi, relay and Composio, so they need no box and no keys.

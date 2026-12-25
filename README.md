<p align="center">
  <img src="web/icon.svg" alt="Telly, a smiling little TV" width="160">
</p>

<h1 align="center">Telly</h1>

<p align="center"><b>Put it on the TV, from your own phone.</b><br>
A tiny, friendly remote for a cheap TV box running LibreELEC.</p>

---

## Why I made this

I had a cheap little TV box and a simple wish: put Linux on it and send videos to it.

It was not simple. There was a USB stick to flash and a toothpick to poke into a hole. A graphics driver
crashed until I picked a different device tree. YouTube wanted its own API keys, then dubbed videos into
English, then froze halfway with a 403. And after all that, picking a video still meant typing with a TV remote,
one letter... at... a... time.

All I wanted was to sit on the sofa, pull out my phone and say *"play something relaxing for the rain"*.

So I made Telly: one small program that lives on the box and gives everyone at home a cute web page.
No app to install, no account to make. Open it, tap, watch.

If you have ever lost a whole evening to "it should only take five minutes", this one's for you. 📺

## What it can do

- **💬 Chat.** Tell it what you're in the mood for, in Indonesian or whatever you speak. Vague? It suggests
  a few picks. Clear? It plays, queues, pauses or skips. Your phone keyboard's mic works too.
  *(Needs an AI relay key, see below.)*
- **🔍 Search.** Search YouTube with thumbnails and tap to play. The same box takes a pasted link.
- **📚 Mine.** Your own playlists, liked videos and subscriptions, tap to play. Ask the chat too:
  *"puterin dari playlist aku"*. *(Needs a Composio key, see below.)*
- **🎮 Remote.** Arrows, OK, Back, Home and Menu, like the remote you just lost in the sofa.
- **⏯️ Remote row.** Previous, pause, play, next, mute and volume, always at the bottom. No AI, no waiting.
- **📲 Share from your phone.** Send a link from the YouTube app's Share menu with HTTP Shortcuts.
  [Setup steps](docs/http-shortcuts.md).

It's written in Rust, the whole program is under 2 MB, and the page is plain HTML with no frameworks.

## What you need

- An **aarch64 box running LibreELEC**, with SSH on. I use an Amlogic S905L with about 800 MB of RAM.
- The **YouTube add-on** (`plugin.video.youtube`) set up with [your own API key](https://github.com/anxdpanic/plugin.video.youtube/issues/1095).
- Kodi's **"allow remote control from applications on this system"** turned on.
- A computer with **Rust**, to build and install it once. After that the computer can stay off.

## Install

```sh
rustup target add aarch64-unknown-linux-musl
deploy/install.sh root@<box-ip>    # build, copy, start, health check
```

Then open `http://<box-ip>:8765/` on any phone on your Wi-Fi. A video can take half a minute to start on a
slow box, so give it a moment.

**Tip:** reserve the box's IP in your router, then print it as a QR code and stick it by the TV for guests.

## Turn on the chat (optional)

Telly talks to any OpenAI-compatible endpoint that supports tool calls. Set `relay_url`, `relay_key` and, if
needed, `relay_model` in `/storage/.config/telly.toml` on the box
([example](deploy/telly.example.toml)), then run `systemctl restart telly`.

Without a key, search, the remote and link sharing still work.

## Show your own YouTube (optional)

Connect your YouTube account in [Composio](https://composio.dev), then set `composio_key` (your consumer key)
in `/storage/.config/telly.toml` on the box and run `systemctl restart telly`. Telly only reads. Without a key
the Mine tab stays hidden. Each list shows its first 25 to 50 entries.

Anyone on your Wi-Fi who opens the page can then see these lists. Their names are not sent to the AI relay.

## Good to know

- **It's for your home network.** The web page needs no password, so **anyone on your Wi-Fi can use it**.
  Outside addresses and requests from other websites are refused. It's plain HTTP, so don't expose it to the internet.
- **What the AI sees:** your chat messages and its own earlier choices, and nothing else from the box. Whoever runs
  the relay can read them, so don't type secrets.
- **Search uses your YouTube API quota,** which the add-on shares.
- **YouTube only for now:** single videos, no playlist or direct video links.

## For developers

```sh
cargo test
```

`POST /api/send` takes `Authorization: Bearer <token>` and either `{"text": "..."}` or the shared text itself.
The token is generated on the box, in `/storage/.config/telly.toml`. `GET /healthz` needs no token.

To remove Telly from the box:

```sh
systemctl disable --now telly
rm -r /storage/telly /storage/.config/telly.toml /storage/.config/system.d/telly.service
```

## License

[MIT](LICENSE). Borrow it, tweak it, give your own TV a face.

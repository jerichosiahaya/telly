<p align="center">
  <img src="server/web/icon.svg" alt="Telly, a smiling little TV" width="160">
</p>

<h1 align="center">Telly</h1>

<p align="center"><b>A cheap Android TV box, turned into a cozy TV for the whole home.</b><br>
LibreELEC and Kodi, a phone remote you can chat with, a matching skin, and notes on making it all run smoothly.</p>

---

## Why I made this

I had a cheap little TV box and a simple wish: put Linux on it and send videos to it.

It was not simple. There was a USB stick to flash and a toothpick to poke into a hole. A graphics driver
crashed until I picked a different device tree. YouTube wanted its own API keys, then dubbed videos into
English, then froze halfway with a 403. And after all that, picking a video still meant typing with a TV remote,
one letter... at... a... time.

All I wanted was to sit on the sofa, pull out my phone and say *"play something relaxing for the rain"*.

So I made Telly. It started as one small program that lives on the box and gives everyone at home a cute web page.
No app to install, no account to make. Open it, tap, watch.

Then the TV itself got a makeover: lighter settings, its own skin, and Netflix and Prime Video next to YouTube.
Now this repo is the whole thing, from an empty USB stick to the sofa.

If you have ever lost a whole evening to "it should only take five minutes", this one's for you. 📺

## What it can do

**On your phone**

- **💬 Chat.** Tell it what you're in the mood for, in Indonesian or whatever you speak. Vague? It suggests
  a few picks. Clear? It plays, queues, pauses or skips. Your phone keyboard's mic works too.
  *(Needs an AI relay key, see below.)*
- **🔍 Search.** Search YouTube with thumbnails and tap to play. The same box takes a pasted link.
- **📚 Mine.** Your own playlists, liked videos and subscriptions, tap to play. Ask the chat too:
  *"puterin dari playlist aku"*. *(Needs a Composio key, see below.)*
- **🎮 Remote.** Arrows, OK, Back, Home and Menu, like the remote you just lost in the sofa.
- **⌨️ Typing.** When the TV opens its on-screen keyboard, type on your phone in the Remote tab instead.
- **⏯️ Remote row.** Previous, pause, play, next, mute and volume, always at the bottom. No AI, no waiting.
- **📲 Share from your phone.** Send a link from the YouTube app's Share menu with HTTP Shortcuts.
  [Setup steps](docs/http-shortcuts.md).

**On the TV**

- **🧸 A matching skin.** A light, cozy look for Kodi, with a smiling mascot.
- **🎄 Dressed for the holidays.** The home screen changes by itself for Christmas, New Year and Chinese New Year.
- **🍿 YouTube, Netflix and Prime Video in one menu.** The last two are optional, need your own subscription, and show up
  once their add-ons are installed. *(Prime Video plays on my box; Netflix isn't confirmed yet.)*
- **🎮 Games for two.** Pong, trivia, Connect Four and five more, with your phones as controllers. [Telly Games](games/README.md).
- **🪶 Tuned for a weak box.** The settings that keep Kodi usable with 800 MB of RAM, and fixes for the problems I hit.
  [Box setup](docs/box-setup.md).

The web page works in any phone's browser, iPhone included, so there is no app to install.

## The skin

<p align="center">
  <img src="docs/screenshots/skin-home.png" alt="Home screen: a menu with YouTube, Netflix, Prime Video and Games, the mascot and a QR code" width="720"><br>
  <img src="docs/screenshots/skin-addons.png" alt="Add-on browser" width="357">
  <img src="docs/screenshots/skin-settings.png" alt="System settings" width="357"><br>
  <sub>Taken on the real box. The QR code shows a made-up address.</sub>
</p>

Cream background, sage panels, and a peach pill that always shows where the remote is. The mascot smiles when
something plays and dozes off when nobody is around. [How to build it, install it and switch back](skin/README.md).

On holidays it dresses up: snow and a Santa hat for Christmas, fireworks for New Year, lanterns and an angpao for
Chinese New Year. The box's date decides, and the everyday look comes back afterwards.

<p align="center">
  <img src="docs/screenshots/skin-christmas.png" alt="Home screen at Christmas: green, with lights, snow and the mascot in a Santa hat" width="357">
  <img src="docs/screenshots/skin-lunar-new-year.png" alt="Home screen at Chinese New Year: red, with lanterns and the mascot holding an angpao" width="357">
</p>

## The games

<p align="center">
  <img src="docs/screenshots/games-menu.png" alt="Games menu with the games and a QR code to join" width="357">
  <img src="docs/screenshots/games-connect-four.png" alt="Connect Four on the TV" width="357">
</p>

Two players, two phones: scan the code, tap Join, and your phone becomes the paddle, the buzzer or the arrows.
[All eight games, and how to add one](games/README.md).

## What's inside

```
phone browser ──► server (on the box) ──► Kodi + skin ──► YouTube add-on ──► TV
                     ├─► YouTube search
                     ├─► AI relay (optional, for chat)
                     └─► Composio (optional, for your own playlists)
```

| Folder | What it is | Start here if you want to |
|---|---|---|
| [`server/`](server/README.md) | A small Rust program and the web page it serves | use Telly, change the page, add a button |
| [`skin/`](skin/README.md) | The Kodi skin: our changes to Confluence, and a script that builds it | change how the TV looks |
| [`games/`](games/README.md) | A Kodi add-on with two-player games | play Pong or trivia, or add a game |
| [`docs/`](docs/) | [Box setup](docs/box-setup.md), [phone sharing](docs/http-shortcuts.md) and screenshots | start from an empty USB stick, or share from the YouTube app |

The server and skin are independent: use the server with any skin, or the skin without the server.

## What you need

Starting with a plain Android box? Do the [box setup](docs/box-setup.md) first.

- An **aarch64 box running LibreELEC 12** (Kodi 21), with SSH on. I use an Amlogic S905L with about 800 MB of RAM.
- The **YouTube add-on** (`plugin.video.youtube`) set up with [your own API key](https://github.com/anxdpanic/plugin.video.youtube/issues/1095).
- Kodi's **"allow remote control from applications on this system"** turned on.
- A computer with **Rust**, to build and install it once. After that the computer can stay off.

## Install

```sh
git clone https://github.com/jerichosiahaya/telly && cd telly
rustup target add aarch64-unknown-linux-musl
server/deploy/install.sh root@<box-ip>    # build, copy, start, health check
```

Then open `http://<box-ip>:8765/` on any phone on your Wi-Fi. A video can take half a minute to start on a
slow box, so give it a moment.

**Tip:** reserve the box's IP in your router so the address stays the same.

Want more? [Turn on chat](server/README.md#chat-optional), [show your own playlists](server/README.md#your-own-youtube-optional),
[share from the YouTube app](docs/http-shortcuts.md) or [install the skin](skin/README.md).

## Good to know

- **It's for your home network.** The web page needs no password, so **anyone on your Wi-Fi can use it**.
  Outside addresses and requests from other websites are refused. It's plain HTTP, so don't expose it to the internet.
- **What the AI sees:** your chat messages and its own earlier choices, and nothing else from the box. Whoever runs
  the relay can read them, so don't type secrets. Telly itself keeps no chat history.
- **Search uses your YouTube API quota,** which the add-on shares.
- **Search, chat and links are YouTube only.** A pasted link has to be a single video. For Netflix and Prime Video, use
  the TV menu with the Remote tab.
- **Not affiliated** with LibreELEC, Kodi, YouTube, Netflix or Amazon. No add-ons, logins or videos are included here.

## License

The server, web page and docs are [MIT](LICENSE). The skin is based on Kodi's Confluence, so `skin/` is
[GPL v2](skin/LICENSE), and its Nunito font is under the [Open Font License](skin/fonts/OFL.txt).
Borrow it, tweak it, give your own TV a face.

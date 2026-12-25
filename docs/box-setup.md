# Setting up the box

How a cheap Q3 mini Android TV box became the TV this repo is made for. These are notes from one box, not a
guarantee: boxes sold under the same name can have different parts inside.

**My box:** Amlogic S905L, about 800 MB of RAM, LibreELEC 12.2.1 (Kodi 21.3) running from a USB stick. Android stays
on the box, untouched.

## 1. LibreELEC on a USB stick

1. Download the **AMLGX "box" image** from [LibreELEC](https://libreelec.tv/downloads/) and write it to a stick with
   any image writer. This erases the stick.
2. Open `uEnv.ini` on the stick's `LIBREELEC` partition and set the device tree. This one works on my box:

   ```
   dtb_name=/amlogic/meson-gxlx-s905l-p271.dtb
   ```

   `meson-gxl-s905x-p212.dtb` crashed the graphics driver. If yours crashes or stays black, try another one from the
   `amlogic` folder.
3. Unplug the box and put the stick in. Push a toothpick into the reset button, often hidden inside the AV jack, and
   hold it while you plug the power back in. Let go when the picture changes, after about 10 seconds.
4. Turn on SSH in the first-run wizard, and choose your own password.

Use a good stick. Mine keeps dropping its USB connection, and Kodi freezes for a moment when it does. Try the
other USB port first, then another stick.

## 2. Make Kodi lighter

| Setting | Value |
|---|---|
| Screen resolution | 1366x768, or 720p. Videos then play at that size too |
| Skin | Confluence, or [Telly](../skin/README.md), which is built on it |
| Video thumbnails, chapter thumbnails, media info extraction | off |
| Add-on updates | never check, so a working add-on stays as it is |

Stop Kodi and copy `/storage/.kodi/userdata/guisettings.xml` somewhere before you edit it by hand. Kodi overwrites the
file when it exits.

## 3. YouTube

Install the add-on from Kodi's own repository and give it
[your own API key](https://github.com/anxdpanic/plugin.video.youtube/issues/1095). Then, in its settings:

- **Auto-play suggested videos: on.** When a video ends, a related one starts. Queue something and it goes first.
- **H.264 only, 720p at most.** Turn VP9, AV1 and HDR off.
- **Dubbed in English?** Turn off "Prefer dubbed audio" and "Prefer automatically translated dubbed audio".
- **Freezes after a few seconds with 403 errors in the log?** It's
  [a known problem in 7.4.4](https://github.com/anxdpanic/plugin.video.youtube/issues/1483). I added
  `'_use_adaptive': False` to the `android_vr` block of the add-on's `request_client.py`. An update removes the change.

## 4. Netflix and Prime Video (optional)

Both need **your own paid subscription**, and Google's Widevine, which Kodi offers to install and asks you to accept.
The add-ons are unofficial: they can stop working at any time, and they handle your login, so choose them with care.
Expect standard definition.

- **Prime Video** (`plugin.video.amazon-test`) plays on my box. When a video wouldn't start, the cause was a slow video
  server. Changing the preferred server from Auto to **Akamai** in the add-on's settings fixed it.
- **Netflix** (`plugin.video.netflix`) is installed, but I haven't confirmed that it plays yet.

With the Telly skin, each one appears in the home menu once its add-on is installed.

## 5. Telly

Install [the server](../server/README.md) to use your phone as the remote, and [the skin](../skin/README.md) if you like
the look.

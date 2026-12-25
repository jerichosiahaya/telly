# The Telly skin

<p align="center"><img src="art/telly-happy.svg" alt="The mascot, happy" width="110"> <img src="art/telly-awake.svg" alt="Awake" width="110"> <img src="art/telly-sleepy.svg" alt="Asleep" width="110"></p>

A light, cozy look for Kodi 21. Cream background, sage panels, and a peach pill on whatever is focused.
No wallpaper, no blur, and one short fade instead of moving menus.

<!-- screenshots -->

## How it works

The skin is Kodi's [Confluence](https://github.com/xbmc/skin.confluence) with our changes on top. This folder holds
only the changes. `build.py` takes a Confluence checkout and:

1. replaces its colours, using its own colour names,
2. swaps button and panel images for flat rounded shapes, and recolours the icons,
3. removes shadows, wallpaper and window animations, and adds one fade,
4. puts in our home screen and the Nunito font,
5. draws a QR code to your Telly page,
6. packs every image into one texture file.

| Path | What's there |
|---|---|
| `build.py` | The build. Colours and shapes are tables at the top |
| `1080p/Home.xml` | The home screen, written for Telly |
| `art/` | The mascot's three faces |
| `fonts/` | Nunito in two weights |
| `skin.sh` | Installs the skin and switches between it and Confluence |

## Build and install

On your computer you need Python 3, ImageMagick 7, `rsvg-convert`, `qrencode`, and Kodi's texture packer
(package `kodi-tools-texturepacker` on Arch).

```sh
git clone --depth 1 --branch Omega https://github.com/xbmc/skin.confluence skin/src/confluence
skin/skin.sh root@<box-ip> install skin/src/confluence "$(command -v kodi-TexturePacker)"
skin/skin.sh root@<box-ip> telly
```

`install` only copies the skin. The last command switches to it and restarts Kodi, so the screen goes black for a few
seconds. It refuses while something is playing.

The QR code holds the box's address. If that address changes, run `install` again.

## Go back to Confluence

```sh
skin/skin.sh root@<box-ip> confluence
```

Or on the TV: **Settings > Interface > Skin**. Confluence has to be installed on the box; Telly never changes it.
Kodi's settings from before the last switch are kept in `/storage/telly/guisettings.xml.bak`.

## Change something

- **Colours:** the first lines of `build.py`. `COLORS` is text, `SHAPES` is buttons and panels.
- **The home menu:** the `<item>` entries in `1080p/Home.xml`. Each has a label, an icon and an action.
- **The mascot:** the SVG files in `art/`. Keep the file names.

If something looks wrong, check `/storage/.kodi/temp/kodi.log` on the box for lines that mention the skin.

## License

GPL v2, like Confluence ([LICENSE](LICENSE)). Nunito is under the [Open Font License](fonts/OFL.txt).

# The Telly skin

<p align="center"><img src="art/telly-happy.svg" alt="The mascot, happy" width="110"> <img src="art/telly-awake.svg" alt="Awake" width="110"> <img src="art/telly-sleepy.svg" alt="Asleep" width="110"></p>

A light, cozy look for Kodi 21. Cream background, sage panels, and a peach pill on whatever is focused.
No wallpaper, no blur, and one short fade instead of moving menus.

<p align="center">
  <img src="../docs/screenshots/skin-home.png" alt="Home screen: a menu with YouTube, Netflix, Prime Video and Games, the mascot and a QR code" width="720"><br>
  <img src="../docs/screenshots/skin-addons.png" alt="Add-on browser" width="357">
  <img src="../docs/screenshots/skin-settings.png" alt="System settings" width="357"><br>
  <sub>Taken on the real box. The QR code shows a made-up address.</sub>
</p>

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
| `1080p/Seasons.xml` | Holiday decorations for the home screen, and their dates |
| `art/` | The mascot's three faces, what it wears, and the decorations |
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

## Holidays

The home screen dresses up by itself, using the box's date: Christmas (1 to 26 December), New Year (31 December and
1 January) and Chinese New Year (a week before to two weeks after; dates are filled in up to 2031). To preview one:

```sh
ssh root@<box-ip> 'kodi-send -a "Skin.SetString(Season,newyear)"'   # or christmas, lunar, off
ssh root@<box-ip> 'kodi-send -a "Skin.Reset(Season)"'               # back to the calendar
```

## Change something

- **Colours:** the first lines of `build.py`. `COLORS` is text, `SHAPES` is buttons and panels.
- **The home menu:** the `<item>` entries in `1080p/Home.xml`. Each has a label, an icon and an action.
- **The mascot:** the SVG files in `art/`. Keep the file names.

If something looks wrong, check `/storage/.kodi/temp/kodi.log` on the box for lines that mention the skin.

## License

GPL v2, like Confluence ([LICENSE](LICENSE)). Nunito is under the [Open Font License](fonts/OFL.txt).

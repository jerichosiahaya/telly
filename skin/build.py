#!/usr/bin/env python3
"""Builds the Telly skin from Confluence: recolours it, flattens it, and adds our home screen.

    skin/build.py <confluence checkout> <kodi-TexturePacker> <output folder> [address for the QR code]

Needs ImageMagick, rsvg-convert, and qrencode for the QR code. README.md next to this file explains the parts.
"""
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).parent

CREAM, SAGE, SAGE_DARK, PEACH, CORAL, INK = "#fff6e9", "#dceadf", "#a9c9b8", "#ffb8a3", "#ff7a68", "#3b2f4a"
# Confluence's colour names, kept so its 99 files need no edit. "white" is its normal text colour.
COLORS = {
    "white": INK, "grey": "#5d5170", "grey2": "#75698a", "grey3": "#94899f", "black": INK,
    "blue": "#2f7a70", "selected": "#c2452f", "invalid": "#d02020", "orange": "#c2452f", "green": "#2f7a70", "red": "#d02020", "cream": CREAM,
}

# Images redrawn as flat shapes: name -> (colour, corner radius).
SHAPES = {
    "pill": (PEACH, 20), "pill-off": ("#ffffff99", 20), "panel": (SAGE, 24), "pill-white": ("white", 20), "panel-white": ("white", 24), "white": ("white", 0),
    "button-focus": (PEACH, 5), "button-focus2": (PEACH, 5), "MenuItemFO": (PEACH, 5), "folder-focus": (PEACH, 5),
    "StackFO": (PEACH, 5), "VideoWindowFO": (PEACH, 2), "SubMenuBack-MiddleFO": (PEACH, 5), "HomeSubFO": (PEACH, 5),
    "KeyboardCornerBottom": (PEACH, 20), "KeyboardCornerTop": (PEACH, 20),
    "KeyboardCornerBottomNF": ("#ffffff99", 20), "KeyboardCornerTopNF": ("#ffffff99", 20), "KeyboardEditArea": ("white", 10),
    "button-nofocus": ("#ffffff99", 5), "black-back2": ("#eef5ee", 3), "HomeSubNF": (SAGE, 5), "ThumbBorder": ("none", 0),
    "DialogBack": (SAGE, 20), "DialogBack2": (SAGE, 20), "RecentAddedBack": (SAGE, 12), 
    "black-back": ("#fff6e9d8", 0), "HomeNowPlayingBack": (CREAM, 0), "MediaBladeSub": (SAGE, 0), "InfoMessagePanel": (SAGE, 12),
    "DialogContextTop": (SAGE, 0), "DialogContextMiddle": (SAGE, 0), "DialogContextBottom": (SAGE, 0),
    "SubMenuBack-Header": (SAGE, 0), "SubMenuBack-MiddleNF": (SAGE, 0), "SubMenuBack-Footer": (SAGE, 0),
    "separator": (SAGE_DARK, 0), "separator2": (SAGE_DARK, 0), "separator_vertical": (SAGE_DARK, 0), "hint-overlay": (SAGE, 0),
    "seekslider": (SAGE_DARK, 4), "seekslider2": (SAGE_DARK, 4), "ProgressBack": ("#ffffff", 4), "ProgressMid": (CORAL, 4),
    "OSDProgressBack": ("#ffffff", 8), "OSDProgressMid": (CORAL, 8), "OSDProgressMidLight": (SAGE_DARK, 8),
    # Shine, shadows, reflections and row backgrounds: gone.
    **dict.fromkeys(["MenuItemNF", "ContentPanelMirror", "floor", "dialogheader", "GlassOverlay", "ThumbShadow", "ThumbBG",
                     "HomeOverlay1", "gradient", "SideFade", "HomeSubEnd", "HomeBack", "HomeSeperator", "Confluence_Logo",
                     "Fanart_Fallback_Small", "MediaItemDetailBG", "diffuse_mirror2", "diffuse_mirror3"], ("none", 0)),
}
# Confluence image -> (ours, slice border), wherever it is used as a button or a panel.
SWAPS = {
    **dict.fromkeys(["button-focus", "button-focus2", "MenuItemFO", "KeyboardKey", "floor_buttonFO", "ShutdownButtonFocus"], ("pill", 20)),
    **dict.fromkeys(["button-nofocus", "KeyboardKeyNF", "floor_button", "ShutdownButtonNoFocus"], ("pill-off", 20)),
    **dict.fromkeys(["ContentPanel", "OverlayDialogBackground"], ("panel", 24)),
}
KEEP = re.compile(r"PVR-|pointer-|OverlaySpoiler|icon-mute|color-button-box|Fanart_Diffuse|Calibrate")
FADE = '<animation effect="fade" time="150">{}</animation>'


jobs = []


def magick(*args):
    """Queued: main() runs them side by side. PNG32, because the packer swaps red and blue in palette images."""
    jobs.append(["magick", *map(str, args[:-1]), "-depth", "8", f"PNG32:{args[-1]}"])


def xml(text, name):
    # One quick fade is all that moves. Conditional animations stay: they place things, such as the side menu.
    text = re.sub(r'<animation(?! effect="[a-z]+"[^>]*condition=)[^>]*>\s*(WindowOpen|WindowClose|Visible|Hidden|VisibleChange|Focus|Unfocus|UnFocus)\s*</animation>', "", text)
    text = re.sub(r'<animation[^>]*>\s*(WindowOpen|WindowClose)\s*</animation>', "", text)
    text = re.sub(r'<animation type="\w+"[^>]*>.*?</animation>', "", text, flags=re.S)
    text = text.replace("<include>VisibleFadeEffect</include>", "")
    text = re.sub(r"\s*<shadowcolor>[^<]*</shadowcolor>", "", text)

    def swap(m):
        ours, border = SWAPS[m[3]]
        attrs = re.sub(r'\s*border="[^"]*"', "", m[2])
        return f'<{m[1]}{attrs} border="{border}">{ours}.png<'
    text = re.sub(r"<(texture|texturefocus|texturenofocus|alttexturefocus|alttexturenofocus)([^>]*)>(%s)\.png<" % "|".join(SWAPS), swap, text)
    text = re.sub(r"special://skin/backgrounds/(settings|tv|media-overlay)\.jpg", "HomeBack.png", text)

    if name == "Includes.xml":
        text = text.replace("<includes>", '<includes>\n\t<include file="Seasons.xml" />', 1)
        assert "Seasons.xml" in text
        both = FADE.format("WindowOpen") + FADE.format("WindowClose")
        for include, body in [("Window_OpenClose_Animation", both), ("dialogeffect", "<depth>DepthDialog</depth>" + both)]:
            text, n = re.subn(rf'(<include name="{include}">).*?(</include>)', rf"\g<1>{body}\g<2>", text, flags=re.S)
            assert n == 1, include
    if name == "IncludesBackgroundBuilding.xml":
        # A plain cream screen instead of wallpaper, fanart and the video behind the menus.
        plain = '<control type="image"><depth>DepthBackground</depth><include>BackgroundDimensions</include><texture colordiffuse="cream">white.png</texture></control>'
        text, n = re.subn(r'(<include name="CommonBackground">).*?(\n\t</include>)', rf"\g<1>{plain}\g<2>", text, count=1, flags=re.S)
        assert n == 1
    if name == "Font.xml":
        text = text.replace("Roboto-", "Nunito-")
    return text


def art(source, out):
    """Every Confluence image, redrawn or recoloured at the size a 720p screen shows it."""
    for image in sorted(source.rglob("*.png")) + sorted(source.rglob("*.jpg")):
        rel = image.relative_to(source)
        target = out / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        name = image.stem
        if len(rel.parts) == 1 and (name in SHAPES or name in SWAPS):
            continue
        if len(rel.parts) > 1 or KEEP.search(name) or image.suffix == ".jpg":
            shutil.copy(image, target)
        elif name.startswith("Default"):
            # Blue folders become teal, and the see-through dark square behind them goes.
            magick(image, "-channel", "A", "-level", "78%,100%", "+channel", "-modulate", "115,75,82", "-resize", "192x192>", target)
        elif re.fullmatch(r"OSD\w+FO", name):
            # The focused player button: the plain icon on a peach disc.
            plain = source / f"{name[:-2]}NF.png"
            magick("-size", "48x48", "xc:none", "-fill", PEACH, "-draw", "circle 23.5,23.5 23.5,1",
                   "(", plain, "-resize", "48x48!", "-channel", "A", "-evaluate", "multiply", "1.8", "+channel", "-fill", INK, "-colorize", "100", ")", "-composite", target)
        elif m := re.fullmatch(r"scroll-(up|down)(-focus)?-2", name):
            points = "32,20 50,44 14,44" if m[1] == "up" else "32,44 50,20 14,20"
            magick("-size", "64x64", "xc:none", "-fill", CORAL if m[2] else INK, "-draw", f"polygon {points}", target)
        elif name.startswith("DialogCloseButton"):
            magick("-size", "64x32", "xc:none", "-fill", PEACH if "focus" in name else SAGE_DARK, "-draw", "roundrectangle 0,0 63,31 12,12",
                   "-stroke", INK, "-strokewidth", "3", "-draw", "line 25,9 39,23 line 39,9 25,23", target)
        else:
            focus = re.search(r"focus|Mid|nib$", name) and "nofocus" not in name
            colour = CORAL if focus else SAGE_DARK if name.startswith("ScrollBar") else INK
            boost = "1.8" if re.fullmatch(r"OSD\w+NF", name) else "3" if name.startswith("ScrollBar") else "1"
            magick(image, "-alpha", "set", "-channel", "A", "-evaluate", "multiply", boost, "+channel", "-fill", colour, "-colorize", "100", target)
    for name, (colour, radius) in SHAPES.items():
        size = max(16, 2 * radius + 8)
        target = out / f"{name}.png"
        if radius:
            magick("-size", f"{size}x{size}", "xc:none", "-fill", colour, "-draw", f"roundrectangle 0,0 {size - 1},{size - 1} {radius},{radius}", target)
        else:
            magick("-size", "16x16", f"xc:{colour}", target)
    for face in (HERE / "art").glob("*.svg"):
        size = ["-w", "240"] if face.stem.startswith("telly-") else []
        subprocess.run(["rsvg-convert", *size, "-o", out / f"{face.stem}.png", face], check=True)


def main():
    if len(sys.argv) not in (4, 5):
        sys.exit(__doc__)
    source, packer, out = Path(sys.argv[1]), Path(sys.argv[2]).resolve(), Path(sys.argv[3])
    if out.name != "skin.telly":
        sys.exit("the output folder must be named skin.telly")
    shutil.rmtree(out, ignore_errors=True)
    for folder in ("1080p", "colors", "media", "extras", "resources"):
        (out / folder).mkdir(parents=True)

    for file in (source / "1080p").glob("*.xml"):
        (out / "1080p" / file.name).write_text(xml(file.read_text("utf-8"), file.name), "utf-8")
    for ours in (HERE / "1080p").glob("*.xml"):
        shutil.copy(ours, out / "1080p" / ours.name)
    colors = "".join(f'\t<color name="{n}">FF{c[1:].upper()}</color>\n' for n, c in COLORS.items())
    (out / "colors" / "defaults.xml").write_text(f'<?xml version="1.0" encoding="UTF-8"?>\n<colors>\n{colors}</colors>\n')
    shutil.copytree(HERE / "fonts", out / "fonts")
    for language in ("en_gb", "id_id"):
        name = f"resource.language.{language}"
        shutil.copytree(source / "language" / name, out / "language" / name)
    shutil.copy(HERE / "addon.xml", out)
    shutil.copy(HERE / "LICENSE", out / "LICENSE.txt")
    subprocess.run(["rsvg-convert", "-w", "256", "-h", "256", "-b", CREAM, "-o", out / "resources" / "icon.png", HERE / "art" / "telly-happy.svg"], check=True)
    if len(sys.argv) == 5:
        subprocess.run(["qrencode", "-s", "8", "-m", "2", "--foreground", INK[1:], "-o", out / "extras" / "qr.png", sys.argv[4]], check=True)

    with tempfile.TemporaryDirectory() as media:
        art(source / "media", Path(media))
        with ThreadPoolExecutor(4) as pool:
            list(pool.map(lambda job: subprocess.run(job, check=True), jobs))
        subprocess.run([packer, "-dupecheck", "-input", media, "-output", (out / "media" / "Textures.xbt").resolve()], check=True, stdout=subprocess.DEVNULL)


main()

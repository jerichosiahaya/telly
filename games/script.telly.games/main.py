"""Telly Games: the menu and the TV screen. One game at a time; Back closes it."""
import importlib
import json
import random
import time
import urllib.request
from pathlib import Path

import xbmc
import xbmcaddon
import xbmcgui

from room import Room, Server

HERE = Path(__file__).parent
BACK = (9, 10, 92)  # Kodi's parent-folder, close and back actions
# Menu button -> module, class, and the kind of questions it needs.
GAMES = {
    101: ("pong", "Pong", None),
    102: ("trivia", "Trivia", "trivia"),
    103: ("emoji", "Emoji", "emoji"),
    104: ("quickdraw", "QuickDraw", None),
    105: ("tug", "Tug", None),
    106: ("trails", "Trails", None),
    107: ("connect4", "Connect4", None),
    108: ("tumble", "Tumble", None),
}
FRAME = 1 / 30


def questions(kind):
    """From Telly's store. Without it, the ones that came with the add-on."""
    try:
        ask = urllib.request.Request("http://127.0.0.1:8765/web/trivia", json.dumps({"kind": kind}).encode(), {"Content-Type": "application/json"})
        with urllib.request.urlopen(ask, timeout=3) as reply:
            found = json.load(reply)
    except (OSError, ValueError) as e:
        xbmc.log(f"telly games: no questions from Telly: {e}", xbmc.LOGWARNING)
        found = []
    if len(found) < 10:
        spare = json.loads((HERE / f"{kind}.json").read_text("utf-8"))
        found += random.sample(spare, 10 - len(found))
    return found


class Screen(xbmcgui.WindowXML):
    def __init__(self, *_):
        self.room, self.closed, self.ready = Room(), False, False
        self.shown, self.controls, self.chosen = {}, {}, 101

    def onInit(self):
        self.ready = True

    def onAction(self, action):
        if action.getId() not in BACK:
            return
        if self.room.game:
            self.open(None)
        else:
            self.closed = True

    def onClick(self, control):
        if control in GAMES:
            self.chosen = control
            module, name, kind = GAMES[control]
            # Imported here, so only the game being played is loaded.
            game = getattr(importlib.import_module(module), name)
            self.open(game(questions(kind)) if kind else game())

    def open(self, game):
        with self.room.lock:
            self.room.game = game
        for name in ("phase", "headline", "result", "delays"):
            self.put(name, "")
        self.put("game", type(game).__name__.lower() if game else "")
        if not game:
            self.setFocusId(self.chosen)

    def put(self, name, value):
        # Only what changed: Kodi redraws for every write.
        if self.shown.get(name) != value:
            self.shown[name] = value
            self.setProperty(name, str(value))

    def control(self, id):
        if id not in self.controls:
            self.controls[id] = self.getControl(id)
        return self.controls[id]

    def move(self, id, x, y, width=None, height=None):
        x, y = int(x), int(y)
        if self.shown.get((id, "at")) != (x, y):
            self.shown[id, "at"] = (x, y)
            self.control(id).setPosition(x, y)
        if width and self.shown.get((id, "size")) != (width, height):
            self.shown[id, "size"] = (width, height)
            self.control(id).setWidth(width)
            self.control(id).setHeight(height)

    def paint(self, id, colour):
        if self.shown.get((id, "colour")) != colour:
            self.shown[id, "colour"] = colour
            self.control(id).setColorDiffuse(f"0x{colour}")

    def frame(self, dt):
        room = self.room
        with room.lock:
            game, here = room.game, room.present(time.monotonic())
            ready = game and room.ready(here)
            if ready:
                game.tick(dt)
            # Each once per frame, however often it happened.
            sounds = set(game.sounds) if game else ()
            if game:
                game.sounds.clear()
        # Drawing waits for the screen, so the phones must not wait for it too. At worst one frame mixes old and new.
        for seat in (0, 1):
            self.put(f"player{seat + 1}", "in" if here[seat] else "")
        if not game:
            return
        for sound in sounds:
            xbmc.playSFX(str(HERE / "resources" / "sounds" / f"{sound}.wav"))
        self.put("waiting", "" if ready else "yes")
        self.put("score", f"{game.score[0]} : {game.score[1]}")
        if hasattr(game, "result"):
            self.put("result", game.result())
        else:
            self.put("result", "" if game.winner is None else f"Player {game.winner + 1} wins!")
        self.put("delay", f"Phone delay: {room.ping[0]} ms, {room.ping[1]} ms")
        if getattr(game, "phase", "") == "again":
            self.onClick(self.chosen)
        else:
            game.draw(self)


def main():
    player = xbmc.Player()
    if player.isPlaying():
        if not xbmcgui.Dialog().yesno("Telly Games", "Stop what is playing and open the games?"):
            return
        player.stop()
    screen = Screen("games.xml", xbmcaddon.Addon().getAddonInfo("path"), "Default", "1080i")
    try:
        server = Server(screen.room)
    except OSError as e:
        xbmc.log(f"telly games: {e}", xbmc.LOGERROR)
        xbmcgui.Dialog().ok("Telly Games", "The games are already open, or still closing. Try again in a moment.")
        return
    monitor = xbmc.Monitor()
    xbmc.executebuiltin("InhibitScreensaver(true)")
    try:
        screen.show()
        last, window, left = time.monotonic(), None, False
        while not screen.closed and not monitor.waitForAbort(FRAME):
            now = time.monotonic()
            if screen.ready:
                # Home, or a video sent from a phone, leaves without a Back.
                window = window or xbmcgui.getCurrentWindowId()
                left = xbmcgui.getCurrentWindowId() != window
                if left:
                    break
                # A hiccup of the box slows the game down instead of making the ball jump.
                screen.frame(min(now - last, 0.1))
            last = now
        if not left:
            screen.close()
    finally:
        xbmc.executebuiltin("InhibitScreensaver(false)")
        server.close()


main()

"""Telly Games: the menu and the TV screen. One game at a time; Back closes it."""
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
PONG, TRIVIA = 101, 102
BALL, LEFT, RIGHT = 201, 202, 203
FRAME = 1 / 30


def questions():
    """From Telly's store. Without it, the ones that came with the add-on."""
    try:
        ask = urllib.request.Request("http://127.0.0.1:8765/web/trivia", b"{}", {"Content-Type": "application/json"})
        with urllib.request.urlopen(ask, timeout=3) as reply:
            found = json.load(reply)
    except (OSError, ValueError) as e:
        xbmc.log(f"telly games: no questions from Telly: {e}", xbmc.LOGWARNING)
        found = []
    if len(found) < 10:
        spare = json.loads((HERE / "questions.json").read_text("utf-8"))
        found += random.sample(spare, 10 - len(found))
    return found


class Screen(xbmcgui.WindowXML):
    def __init__(self, *_):
        self.room, self.closed, self.ready, self.shown = Room(), False, False, {}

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
        # Imported here, so only the game being played is loaded.
        if control == PONG:
            from pong import Pong
            self.open(Pong())
        elif control == TRIVIA:
            from trivia import Trivia
            self.open(Trivia(questions()))

    def open(self, game):
        with self.room.lock:
            self.room.game = game
        self.put("game", type(game).__name__.lower() if game else "")
        if not game:
            self.setFocusId(PONG)

    def put(self, name, value):
        # Only what changed: Kodi redraws for every write.
        if self.shown.get(name) != value:
            self.shown[name] = value
            self.setProperty(name, str(value))

    def move(self, control, x, y):
        spot = (int(x), int(y))
        if self.shown.get(control) != spot:
            self.shown[control] = spot
            self.getControl(control).setPosition(*spot)

    def frame(self, dt):
        room = self.room
        with room.lock:
            game, here = room.game, room.present(time.monotonic())
            if game and all(here):
                game.tick(dt)
        # Drawing waits for the screen, so the phones must not wait for it too. At worst one frame mixes old and new.
        for seat in (0, 1):
            self.put(f"player{seat + 1}", "in" if here[seat] else "")
        if not game:
            return
        self.put("waiting", "" if all(here) else "yes")
        self.put("score", f"{game.score[0]} : {game.score[1]}")
        if type(game).__name__ == "Pong":
            self.put("delay", f"Phone delay: {room.ping[0]} ms, {room.ping[1]} ms")
            self.put("result", "" if game.winner is None else f"Player {game.winner + 1} wins!")
            self.draw_pong(game)
        elif game.phase == "again":
            self.onClick(TRIVIA)
        else:
            self.draw_trivia(game)

    def draw_pong(self, game):
        from pong import EDGE, PADDLE_W, WIDTH
        self.move(LEFT, EDGE, game.paddles[0])
        self.move(RIGHT, WIDTH - EDGE - PADDLE_W, game.paddles[1])
        self.move(BALL, game.x, game.y)

    def draw_trivia(self, game):
        question, over = game.question, game.phase == "over"
        self.put("result", game.headline() if over else "")
        if over:
            return
        self.put("en", question["en"])
        self.put("id", question["id"])
        for i, option in enumerate(question["options"]):
            self.put(f"option{i}", f"{'ABCD'[i]}.  {option}")
        self.put("right", question["answer"] if game.phase == "reveal" else "")
        self.put("headline", game.headline())
        self.put("clock", max(0, int(game.left) + 1) if game.phase != "reveal" else "")
        self.put("round", f"{game.number + 1} / {min(10, len(game.pool))}")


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

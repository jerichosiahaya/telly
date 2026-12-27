"""python3 -m unittest games/test_games.py   (needs no box and no Kodi)"""
import http.client
import json
import re
import sys
import time
import unittest
from pathlib import Path

ADDON = Path(__file__).parent / "script.telly.games"
sys.path.insert(0, str(ADDON))
import pong
from room import GONE, Room, Server, is_home_host
from connect4 import Connect4
from emoji import Emoji
from quickdraw import QuickDraw
from trails import COLUMNS, PIECES, ROWS, Trails
from trivia import Trivia
import tumble
from tug import PULL, Tug
from tumble import Side, Tumble

QUESTIONS = json.loads((ADDON / "trivia.json").read_text("utf-8"))


class PongTest(unittest.TestCase):
    def game(self, **state):
        game = pong.Pong()
        game.wait = 0
        for name, value in state.items():
            setattr(game, name, value)
        return game

    def test_fast_ball_meets_the_paddle_and_never_leaves_the_field(self):
        game = self.game(x=140, y=500, vx=-1700, vy=0, paddles=[450, 450])
        game.tick(0.1)
        self.assertGreater(game.vx, 0)
        self.assertEqual(game.score, [0, 0])
        game = self.game(x=900, y=pong.TOP + 5, vx=300, vy=-1300)
        game.tick(0.1)
        self.assertGreaterEqual(game.y, pong.TOP)
        self.assertGreater(game.vy, 0)

    def test_miss_scores_and_seven_wins(self):
        game = self.game(score=[6, 0], x=1900, y=200, vx=1700, vy=0, paddles=[800, 800])
        game.tick(0.1)
        self.assertEqual((game.score, game.winner, game.sounds), ([7, 0], 0, ["win"]))
        game.hear(1, {"again": True})
        self.assertEqual((game.score, game.winner), ([0, 0], None))

    def test_paddles_stay_on_screen(self):
        game = self.game()
        for y in (-5, 7, float("nan"), "x", None, True, 10**400):
            game.hear(0, {"y": y})
            self.assertTrue(pong.TOP <= game.paddles[0] <= pong.HEIGHT - pong.PADDLE_H, y)


class TriviaTest(unittest.TestCase):
    def test_first_buzz_answers_and_a_miss_is_stolen(self):
        game = Trivia(QUESTIONS[:2])
        right = game.question["answer"]
        game.hear(1, {"n": 0, "buzz": True})
        game.hear(0, {"n": 0, "buzz": True})
        self.assertEqual((game.turn, game.phone(0)["show"]), (1, "wait"))
        game.hear(0, {"n": 0, "pick": right})  # not their turn
        game.hear(1, {"n": 0, "pick": (right + 1) % 4})
        self.assertEqual((game.turn, game.phone(0)["show"], game.score), (0, "options", [0, 0]))
        game.hear(0, {"n": 0, "pick": right})
        self.assertEqual((game.score, game.phase), ([1, 0], "reveal"))
        game.tick(10)
        game.hear(0, {"n": 0, "buzz": True})  # late tap for the last question
        self.assertEqual((game.number, game.phase), (1, "buzz"))

    def test_runs_to_the_end_when_nobody_plays(self):
        game = Trivia(QUESTIONS[:3])
        for _ in range(6):
            game.tick(100)
        self.assertEqual((game.phase, game.headline()), ("over", "It's a draw!"))
        game.question, game.phone(0)

    def test_shuffle_keeps_the_answer(self):
        for question in Trivia(QUESTIONS).pool:
            source = next(q for q in QUESTIONS if q["en"]["q"] == question["en"])
            self.assertIn(source["en"]["options"][0], question["options"][question["answer"]])


class MoreGamesTest(unittest.TestCase):
    def test_quick_draw(self):
        game = QuickDraw()
        game.hear(0, {"n": game.number, "buzz": True})
        self.assertEqual((game.score, game.phase), ([0, 1], "reveal"))
        game.tick(3)
        game.hear(1, {"n": game.number - 1, "buzz": True})  # late tap from the round before
        self.assertEqual(game.phase, "wait")
        game.tick(7)
        game.hear(0, {"n": game.number, "buzz": True})
        game.hear(1, {"n": game.number, "buzz": True})
        self.assertEqual(game.score, [1, 1])
        game.score = [5, 1]
        game.tick(3)
        self.assertEqual(game.winner, 0)

    def test_tug(self):
        game = Tug()
        game.hear(0, {"n": game.number, "taps": 9})  # before the start
        self.assertEqual(game.lead, 0)
        game.tick(4)
        for taps in (999, -50, "9", True, None, 2.5):
            game.hear(1, {"n": game.number, "taps": taps})
        self.assertEqual(game.lead, -10)
        while abs(game.lead) < PULL:
            game.hear(1, {"n": game.number, "taps": 5})
        self.assertEqual((game.score, game.phase), ([0, 1], "reveal"))
        game.tick(4)
        game.tick(4)
        game.tick(21)  # nobody pulled: no point
        self.assertEqual(game.score, [0, 1])

    def ride(self, game):
        for _ in range(10000):
            if game.phase == "reveal":
                return
            game.tick(0.1)
        self.fail("nobody crashed")

    def test_trails(self):
        game = Trails()
        self.ride(game)  # straight at each other
        self.assertEqual((game.score, game.text), ([0, 0], "Both crashed!"))
        game.tick(3)
        game.hear(0, {"n": game.number, "turn": 3})  # straight back is ignored
        game.hear(1, {"n": game.number, "turn": 0})
        self.ride(game)
        self.assertEqual(game.score, [1, 0])

    def test_trail_keeps_as_many_pieces_as_there_are_images(self):
        game = Trails()
        game.phase, game.trails[0] = "ride", [[(0, ROWS - 1)]]
        for i in range(PIECES + 6):  # a staircase, up and to the right
            game.trails[1] = [[(COLUMNS - 1, 5)]]
            game.turns[0] = [i % 2]
            game.step()
            self.assertEqual(game.phase, "ride", i)
        self.assertEqual(len(game.trails[0]), PIECES)

    def test_connect_four(self):
        game = Connect4()
        game.hear(1, {"n": game.number, "column": 0})  # not their turn
        self.assertEqual(game.board, {})
        for column in (0, 1, 0, 1, 0, 1, 0):
            for bad in (7, -1, True, "1"):
                game.hear(game.turn, {"n": game.number, "column": bad})
            game.hear(game.turn, {"n": game.number, "column": column})
        self.assertEqual((game.winner, game.score, len(game.line)), (0, [1, 0], 4))
        self.assertEqual(game.result(), "")
        game.tick(4)
        self.assertEqual(game.result(), "Player 1 wins!")
        game.hear(1, {"n": game.number, "again": True})
        self.assertEqual((game.board, game.turn, game.score), ({}, 1, [1, 0]))
        rising = Connect4()
        for column in (0, 1, 1, 2, 2, 3, 2, 3, 3, 6, 3):
            rising.hear(rising.turn, {"n": rising.number, "column": column})
        self.assertEqual(sorted(rising.line), [(0, 0), (1, 1), (2, 2), (3, 3)])

    def test_full_column_and_draw(self):
        game = Connect4()
        for _ in range(8):
            game.hear(game.turn, {"n": game.number, "column": 0})
        self.assertEqual(len(game.board), 6)
        game.board = {(c, r): 9 for c in range(7) for r in range(6) if (c, r) != (6, 5)}
        game.hear(game.turn, {"n": game.number, "column": 6})
        game.tick(4)
        self.assertEqual(game.result(), "It's a draw!")

    def test_emoji_clue_is_on_the_phones(self):
        game = Emoji(json.loads((ADDON / "emoji.json").read_text("utf-8")))
        self.assertTrue(game.phone(0)["clue"])
        self.assertEqual(game.phone(0)["show"], "buzz")


class TumbleTest(unittest.TestCase):
    LINE, SQUARE = tumble.PIECES[2], tumble.PIECES[3]

    def start(self, *here):
        game = Tumble()
        self.assertTrue(game.ready(here))
        game.tick(6)
        return game

    def side(self, piece, cells=()):
        side = Side()
        side.cells = dict.fromkeys(cells, "x")
        side.next = piece
        side.enter()
        return side

    def test_a_full_row_goes_and_the_rest_comes_down(self):
        bottom = tumble.ROWS - 1
        side = self.side(self.SQUARE, [(x, bottom) for x in range(tumble.COLUMNS) if x not in (3, 4)] + [(0, bottom - 1)])
        self.assertEqual(side.drop(), 1)
        self.assertEqual((set(side.cells), side.rows), ({(0, bottom), (3, bottom), (4, bottom)}, 1))

    def test_turning_stays_on_the_board_and_four_turns_change_nothing(self):
        for piece in tumble.PIECES:
            side = self.side(piece)
            side.y = 5
            for _ in range(4):
                side.turn()
            self.assertEqual(sorted(side.shape), sorted(piece[0]))
        side = self.side(self.LINE)
        side.y = 5
        side.turn()
        for _ in range(9):
            side.slide(-1)
        side.turn()
        self.assertEqual({y for _, y in side.shape}, {0})
        self.assertGreaterEqual(side.x, 0)

    def test_alone(self):
        game = self.start(True, False)
        game.hear(1, {"n": game.number, "turn": 2})  # came too late
        self.assertEqual((game.phase, game.sides[1].cells), ("play", {}))
        self.assertEqual(game.phone(1)["show"], "wait")
        for bad in (True, "2", 9, None):
            game.hear(0, {"n": game.number, "turn": bad})
        for _ in range(60):
            game.hear(0, {"n": game.number, "turn": 2})
        game.tick(0.01)
        self.assertEqual((game.phase, game.phone(0)["show"]), ("over", "over"))
        game.hear(0, {"n": game.number, "again": True})
        self.assertEqual((game.phase, game.result()), ("ready", ""))

    def test_together_the_last_one_standing_wins(self):
        game = self.start(True, True)
        self.assertFalse(game.ready((True, False)))
        game.landed(0, 3)
        game.sides[1].drop()
        self.assertEqual(len([1 for colour in game.sides[1].cells.values() if colour == tumble.PUSHED]), 2 * (tumble.COLUMNS - 1))
        for _ in range(60):
            game.hear(1, {"n": game.number, "turn": 2})
        game.tick(0.01)
        self.assertEqual((game.score, game.result()), ([1, 0], "Player 1 wins!"))


class SoundTest(unittest.TestCase):
    def test_every_sound_a_game_asks_for_exists_and_is_used(self):
        # Kodi says nothing when a file is missing.
        asked = set()
        for file in ADDON.glob("*.py"):
            for call in re.findall(r"sounds\.append\((.*)\)", file.read_text("utf-8")):
                asked.update(re.findall(r'"(\w+)"', call))
        self.assertEqual(asked, {file.stem for file in (ADDON / "resources" / "sounds").glob("*.wav")})

    def test_the_moments_that_matter_are_heard(self):
        game = pong.Pong()
        game.wait, game.x, game.y, game.vx, game.vy, game.paddles = 0, 140, 500, -1700, 0, [450, 450]
        game.tick(0.1)
        self.assertEqual(game.sounds, ["pop"])
        game = Trivia(QUESTIONS[:1])
        game.hear(1, {"n": 0, "buzz": True})
        game.hear(1, {"n": 0, "pick": (game.question["answer"] + 1) % 4})
        game.hear(0, {"n": 0, "pick": game.question["answer"]})
        self.assertEqual(game.sounds, ["pip", "oops", "point"])
        game = Connect4()
        for column in (0, 1, 0, 1, 0, 1, 0):
            game.hear(game.turn, {"n": game.number, "column": column})
        self.assertEqual(game.sounds, ["thud"] * 6 + ["win"])
        game = Tumble()
        game.ready((True, False))
        game.tick(6)
        game.hear(0, {"n": game.number, "turn": 2})
        self.assertEqual(game.sounds, ["go", "thud"])


class RoomTest(unittest.TestCase):
    def test_two_seats_and_a_free_one_after_silence(self):
        room = Room()
        one, two = room.join(0), room.join(0)
        self.assertIn("error", room.join(1))
        room.talk({"key": two["key"]}, GONE)
        self.assertIn("error", room.talk({"key": one["key"]}, GONE + 1))
        self.assertIn("error", room.talk({"key": None}, GONE + 1))
        self.assertEqual(room.join(GONE + 1)["seat"], 0)

    def test_over_http(self):
        room = Room()
        server = Server(room, 0)
        port = server.server_address[1]
        phone = http.client.HTTPConnection("127.0.0.1", port)

        def ask(path, body, **headers):
            phone.request("POST", path, body, {"Content-Type": "application/json", **headers})
            reply = phone.getresponse()
            return reply.status, reply.read()

        try:
            keys = [json.loads(ask("/join", "{}")[1])["key"] for _ in range(2)]
            room.game = pong.Pong()
            status, body = ask("/play", json.dumps({"key": keys[1], "y": 0}))
            self.assertEqual((status, json.loads(body)["show"], room.game.paddles[1]), (200, "paddle", pong.TOP))
            self.assertEqual(ask("/play", "{}", **{"Content-Type": "text/plain"})[0], 415)
            self.assertEqual(ask("/play", "{}", Host="evil.example.com")[0], 403)
            self.assertEqual(ask("/play", "x" * 2000)[0], 413)
            self.assertEqual(ask("/play", "[1]")[0], 400)
            phone.request("GET", "/")
            self.assertIn(b"BUZZ", phone.getresponse().read())
            started = time.monotonic()
            for _ in range(200):
                ask("/play", json.dumps({"key": keys[0], "y": 0.5}))
            print(f"\n{(time.monotonic() - started) * 5:.2f} ms per move on this computer")
        finally:
            started = time.monotonic()
            server.close()
        self.assertLess(time.monotonic() - started, 3)

    def test_hosts(self):
        for host, home in [("192.168.1.2:8766", True), ("telly", True), ("libreelec.local:8766", True), ("evil.example.com", False), ("8.8.8.8:80", False), ("", False)]:
            self.assertEqual(is_home_host(host), home, host)


if __name__ == "__main__":
    unittest.main()

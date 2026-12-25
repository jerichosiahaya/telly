"""python3 -m unittest games/test_games.py   (needs no box and no Kodi)"""
import http.client
import json
import sys
import time
import unittest
from pathlib import Path

ADDON = Path(__file__).parent / "script.telly.games"
sys.path.insert(0, str(ADDON))
import pong
from room import GONE, Room, Server, is_home_host
from trivia import Trivia

QUESTIONS = json.loads((ADDON / "questions.json").read_text("utf-8"))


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
        self.assertEqual((game.score, game.winner), ([7, 0], 0))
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

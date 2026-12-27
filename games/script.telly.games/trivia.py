"""Trivia Buzzer: first to buzz answers. Right scores, wrong lets the other one steal."""
import random

ROUNDS = 10
BUZZ, ANSWER, REVEAL = 20, 10, 5  # seconds


def both(en, id):
    return en if en.strip().lower() == id.strip().lower() else f"{en} / {id}"


class Trivia:
    def __init__(self, questions):
        self.pool = [shuffled(q) for q in questions]
        self.score, self.sounds = [0, 0], []
        self.number = -1
        self.next()

    def next(self):
        self.number += 1
        self.turn, self.tried, self.right = None, set(), None
        if self.number >= min(ROUNDS, len(self.pool)):
            self.phase, self.left = "over", 0
            self.sounds.append("win")
        else:
            self.phase, self.left = "buzz", BUZZ

    @property
    def question(self):
        return self.pool[min(self.number, len(self.pool) - 1)]

    def hear(self, seat, message):
        # The number ties a tap to the question it was meant for.
        if message.get("n") != self.number:
            return
        if self.phase == "buzz" and message.get("buzz") is True:
            self.turn, self.phase, self.left = seat, "answer", ANSWER
            self.sounds.append("pop" if seat == 0 else "pip")
        elif self.phase == "answer" and seat == self.turn and message.get("pick") in (0, 1, 2, 3):
            self.pick(message["pick"] == self.question["answer"])
        elif self.phase == "over" and message.get("again") is True:
            self.phase = "again"  # main.py starts a new game, with new questions

    def pick(self, right):
        self.tried.add(self.turn)
        self.sounds.append("point" if right else "oops")
        if right:
            self.score[self.turn] += 1
            self.right = self.turn
        elif len(self.tried) < 2:
            self.turn, self.left = 1 - self.turn, ANSWER
            return
        self.phase, self.left = "reveal", REVEAL

    def tick(self, dt):
        if self.phase in ("over", "again"):
            return
        self.left -= dt
        if self.left > 0:
            return
        if self.phase == "buzz":
            self.phase, self.left = "reveal", REVEAL
            self.sounds.append("oops")
        elif self.phase == "answer":
            self.pick(False)
        else:
            self.next()

    def phone(self, seat):
        base = {"n": self.number}
        if self.phase == "buzz":
            return {**base, "show": "buzz", "text": "Know it? Buzz!"}
        if self.phase == "answer":
            if seat == self.turn:
                return {**base, "show": "options", "text": "Your answer", "options": self.question["options"]}
            return {**base, "show": "wait", "text": "The other player is answering"}
        if self.phase == "reveal":
            return {**base, "show": "wait", "text": "Point for you!" if seat == self.right else "Look at the TV"}
        mine, theirs = self.score[seat], self.score[1 - seat]
        return {**base, "show": "over", "text": "You win!" if mine > theirs else "A draw!" if mine == theirs else "So close!"}

    def headline(self):
        """The line under the question, without the clock."""
        if self.phase == "buzz":
            return "First to buzz answers"
        if self.phase == "answer":
            return f"Player {self.turn + 1} {'steals' if self.tried else 'answers'}"
        if self.phase == "reveal":
            return "Nobody got it" if self.right is None else f"Point for Player {self.right + 1}!"
        return self.result()

    def result(self):
        if self.phase not in ("over", "again"):
            return ""
        a, b = self.score
        return "It's a draw!" if a == b else f"Player {1 if a > b else 2} wins!"

    def draw(self, screen):
        if self.phase in ("over", "again"):
            return
        question = self.question
        screen.put("en", question["en"])
        screen.put("id", question["id"])
        for i, option in enumerate(question["options"]):
            screen.put(f"option{i}", f"{'ABCD'[i]}.  {option}")
        screen.put("right", question["answer"] if self.phase == "reveal" else "")
        screen.put("headline", self.headline())
        screen.put("clock", int(self.left) + 1 if self.phase != "reveal" else "")
        screen.put("round", f"Question {self.number + 1} / {min(ROUNDS, len(self.pool))}")


def shuffled(question):
    """Ready for the screen: both languages joined, options in a new order."""
    order = random.sample(range(4), 4)
    en, id = question["en"], question["id"]
    return {
        "en": en["q"],
        "id": "" if id["q"] == en["q"] else id["q"],
        "options": [both(en["options"][i], id["options"][i]) for i in order],
        "emoji": question.get("emoji", ""),
        "answer": order.index(question["answer"]),
    }

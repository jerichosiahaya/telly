"""Quick Draw: wait for GO!, then the first tap wins the round. Too early gives it to the other one."""
import random
import time

WIN = 5


class QuickDraw:
    def __init__(self):
        self.number, self.sounds = 0, []
        self.restart()

    def restart(self):
        self.score, self.winner = [0, 0], None
        self.next()

    def next(self):
        # The number ties a tap to its round, so a late one can't count as an early one.
        self.number += 1
        self.phase, self.left = "wait", random.uniform(2, 6)

    def hear(self, seat, message):
        if message.get("n") != self.number:
            return
        if self.winner is not None:
            if message.get("again") is True:
                self.restart()
        elif message.get("buzz") is True and self.phase == "wait":
            self.point(1 - seat, f"Player {seat + 1} was too early!")
            self.sounds.append("oops")
        elif message.get("buzz") is True and self.phase == "go":
            self.point(seat, f"Player {seat + 1}! {(time.monotonic() - self.went) * 1000:.0f} ms")
            self.sounds.append("point")

    def point(self, seat, text):
        self.score[seat] += 1
        self.phase, self.text, self.left = "reveal", text, 2.5

    def tick(self, dt):
        if self.winner is not None or self.phase == "go":
            return
        self.left -= dt
        if self.left > 0:
            return
        if self.phase == "wait":
            self.phase, self.went = "go", time.monotonic()
            self.sounds.append("go")
        elif max(self.score) >= WIN:
            self.winner = self.score.index(max(self.score))
            self.sounds.append("win")
        else:
            self.next()

    def phone(self, seat):
        base = {"n": self.number}
        if self.winner is not None:
            return {**base, "show": "over", "text": "You win!" if seat == self.winner else "So close!"}
        if self.phase == "reveal":
            return {**base, "show": "wait", "text": self.text}
        return {**base, "show": "buzz", "label": "TAP", "text": "Tap when the TV says GO!"}

    def draw(self, screen):
        screen.put("phase", self.phase)
        screen.put("headline", {"wait": "Wait for it...", "go": "GO!"}.get(self.phase) or self.text)

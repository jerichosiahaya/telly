"""Tug of War: tap like mad to pull the knot to your side. Best of three."""
PULL = 25  # taps ahead that win a round
SECONDS = 20
WIN = 2
MIDDLE, REACH = 960, 640  # screen units


class Tug:
    def __init__(self):
        self.number, self.sounds = 0, []
        self.restart()

    def restart(self):
        self.score, self.winner = [0, 0], None
        self.next()

    def next(self):
        self.number += 1
        self.lead = 0  # taps of seat 0 minus those of seat 1
        self.phase, self.left = "ready", 3

    def hear(self, seat, message):
        if message.get("n") != self.number:
            return
        taps = message.get("taps")
        if self.winner is not None:
            if message.get("again") is True:
                self.restart()
        elif self.phase == "pull" and type(taps) is int:
            self.lead += min(max(taps, 0), 10) * (1 if seat == 0 else -1)
            if abs(self.lead) >= PULL:
                self.finish()

    def finish(self):
        self.phase, self.left = "reveal", 3
        self.sounds.append("point" if self.lead else "oops")
        if self.lead:
            self.score[0 if self.lead > 0 else 1] += 1

    def tick(self, dt):
        if self.winner is not None:
            return
        self.left -= dt
        if self.left > 0:
            return
        if self.phase == "ready":
            self.phase, self.left = "pull", SECONDS
            self.sounds.append("go")
        elif self.phase == "pull":
            self.finish()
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
            return {**base, "show": "wait", "text": "Look at the TV"}
        return {**base, "show": "mash", "label": "PULL!", "text": "Get ready..." if self.phase == "ready" else "Tap as fast as you can!"}

    def draw(self, screen):
        if self.phase == "ready":
            text = f"Ready... {int(self.left) + 1}"
        elif self.phase == "pull":
            text = f"PULL! {int(self.left) + 1}"
        else:
            text = f"Player {1 if self.lead > 0 else 2} takes the round!" if self.lead else "Even! Again"
        screen.put("headline", text)
        lead = min(max(self.lead, -PULL), PULL)
        # Seat 0 stands on the left and pulls the knot there.
        screen.move(301, MIDDLE - 40 - lead * REACH / PULL, 560)

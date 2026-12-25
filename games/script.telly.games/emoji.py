"""Emoji Guess: trivia with an emoji clue. The clue is on the phones, because the TV's font has no emoji."""
from trivia import Trivia


class Emoji(Trivia):
    def phone(self, seat):
        view = super().phone(seat)
        return view if self.phase in ("over", "again") else {**view, "clue": self.question["emoji"]}

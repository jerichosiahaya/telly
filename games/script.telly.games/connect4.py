"""Connect Four. The loser of a game starts the next one."""
COLUMNS, ROWS = 7, 6
FIRST = 500  # control id of the top left hole
COLOURS = {None: "FFFFF6E9", 0: "FFFF7A68", 1: "FF2F7A70", "won": "FFF6C453"}


class Connect4:
    def __init__(self):
        self.score, self.sounds = [0, 0], []
        self.turn, self.number = 0, 0
        self.restart()

    def restart(self):
        self.board = {}  # (column, row from the bottom) -> seat
        self.line, self.over, self.winner = [], False, None
        self.left = 0
        self.number += 1

    def height(self, column):
        return sum((column, row) in self.board for row in range(ROWS))

    def hear(self, seat, message):
        if message.get("n") != self.number:
            return
        if self.over:
            if message.get("again") is True and self.left <= 0:
                self.restart()
            return
        column = message.get("column")
        if seat != self.turn or type(column) is not int or not 0 <= column < COLUMNS or self.height(column) >= ROWS:
            return
        spot = (column, self.height(column))
        self.board[spot] = seat
        self.number += 1
        self.turn = 1 - seat
        self.line = self.four(spot)
        if self.line:
            self.winner = seat
            self.score[seat] += 1
        # The winning four stay in view for a moment before the result covers them.
        if self.line or len(self.board) == COLUMNS * ROWS:
            self.over, self.left = True, 3
        self.sounds.append("win" if self.line else "oops" if self.over else "thud")

    def four(self, spot):
        seat = self.board[spot]
        for dx, dy in ((1, 0), (0, 1), (1, 1), (1, -1)):
            line = [spot]
            for way in (1, -1):
                x, y = spot
                while self.board.get((x := x + dx * way, y := y + dy * way)) == seat:
                    line.append((x, y))
            if len(line) >= 4:
                return line
        return []

    def tick(self, dt):
        if self.over and self.left > 0:
            self.left -= dt

    def result(self):
        if not self.over or self.left > 0:
            return ""
        return "It's a draw!" if self.winner is None else f"Player {self.winner + 1} wins!"

    def phone(self, seat):
        base = {"n": self.number}
        if self.result():
            return {**base, "show": "over", "text": "A draw!" if self.winner is None else "You win!" if seat == self.winner else "So close!"}
        if self.over or seat != self.turn:
            return {**base, "show": "wait", "text": "Look at the TV" if self.over else "The other player's turn"}
        return {**base, "show": "columns", "text": "Your turn. Pick a column", "open": [self.height(c) < ROWS for c in range(COLUMNS)]}

    def draw(self, screen):
        screen.put("headline", "" if self.over else f"Player {self.turn + 1}'s turn")
        for column in range(COLUMNS):
            for row in range(ROWS):
                spot = (column, row)
                screen.paint(FIRST + (ROWS - 1 - row) * COLUMNS + column, COLOURS["won" if spot in self.line else self.board.get(spot)])

"""Tumble: turn and drop the falling pieces, and fill whole rows to clear them.
Alone, for as many rows as you can. Together, the last one standing wins, and clearing
several rows at once pushes rows up on the other side."""
import random

COLUMNS, ROWS = 8, 14
# As many cells as games.xml has discs: two boards, then four cells each for "next".
BOARD, NEXT = (600, 712), (824, 828)
NEXT_AT = ((60, 400), (1668, 400))
CELL = 48  # in "next"
PIECES = (
    (((0, 0), (1, 0), (2, 0)), "FF5AA9E6"),
    (((0, 0), (0, 1), (1, 1)), "FF9B7EDE"),
    (((0, 0), (1, 0), (2, 0), (3, 0)), "FF5AA9E6"),
    (((0, 0), (1, 0), (0, 1), (1, 1)), "FFF6C453"),
    (((0, 0), (1, 0), (2, 0), (1, 1)), "FFFF7A68"),
    (((0, 0), (0, 1), (1, 1), (2, 1)), "FF2F7A70"),
    (((2, 0), (0, 1), (1, 1), (2, 1)), "FF2F7A70"),
    (((1, 0), (2, 0), (0, 1), (1, 1)), "FFFF9EBB"),
    (((0, 0), (1, 0), (1, 1), (2, 1)), "FFFF9EBB"),
)
PUSHED = "FF8A8296"  # rows from the other player


class Side:
    def __init__(self):
        self.cells = {}  # (column, row from the top) -> colour
        self.rows, self.pushed, self.out = 0, 0, False
        self.next = random.choice(PIECES)
        self.enter()

    def enter(self):
        (self.shape, self.colour), self.next = self.next, random.choice(PIECES)
        self.x, self.y = (COLUMNS - max(x for x, _ in self.shape)) // 2, 0
        self.wait = self.pace()
        self.out = not self.fits(self.shape, self.x, self.y)

    def pace(self):
        """Seconds per row. Faster every eight rows."""
        return max(0.12, 0.8 * 0.85 ** (self.rows // 8))

    def fits(self, shape, x, y):
        return all(0 <= x + dx < COLUMNS and y + dy < ROWS and (x + dx, y + dy) not in self.cells for dx, dy in shape)

    def slide(self, way):
        if self.fits(self.shape, self.x + way, self.y):
            self.x += way

    def turn(self):
        tall, wide = max(y for _, y in self.shape), max(x for x, _ in self.shape)
        turned = tuple((tall - y, x) for x, y in self.shape)
        x = self.x + (wide - tall) // 2
        # Against a wall or a neighbour, it may shift a little.
        for shift in (0, -1, 1, -2, 2):
            if self.fits(turned, x + shift, self.y):
                self.shape, self.x = turned, x + shift
                return

    def fall(self):
        """One row down. When it lands, returns how many rows that cleared."""
        self.wait = self.pace()
        if self.fits(self.shape, self.x, self.y + 1):
            self.y += 1
            return None
        self.cells.update(((self.x + dx, self.y + dy), self.colour) for dx, dy in self.shape)
        full = [y for y in range(ROWS) if all((x, y) in self.cells for x in range(COLUMNS))]
        if full:
            self.cells = {(x, y + sum(y < gone for gone in full)): colour for (x, y), colour in self.cells.items() if y not in full}
        self.rows += len(full)
        if self.pushed:
            gap = random.randrange(COLUMNS)
            self.cells = {(x, y - self.pushed): colour for (x, y), colour in self.cells.items() if y >= self.pushed}
            self.cells.update(((x, y), PUSHED) for y in range(ROWS - self.pushed, ROWS) for x in range(COLUMNS) if x != gap)
            self.pushed = 0
        self.enter()
        return len(full)

    def drop(self):
        while (cleared := self.fall()) is None:
            pass
        return cleared

    def seen(self):
        """Every cell to show, the falling piece included."""
        return {**self.cells, **{(self.x + dx, self.y + dy): self.colour for dx, dy in self.shape}}


class Tumble:
    def __init__(self):
        self.score, self.best, self.number, self.sounds = [0, 0], 0, 0, []
        self.restart()

    def restart(self):
        self.number += 1
        self.phase, self.left, self.playing = "ready", 5, []
        self.sides, self.changed = [Side(), Side()], {0, 1}
        self.winner, self.text = None, ""

    def ready(self, here):
        """Unlike the other games, one phone is enough. Who is in when it starts, plays."""
        if self.phase == "ready":
            self.playing = [seat for seat in (0, 1) if here[seat]]
            return any(here)
        return all(here[seat] for seat in self.playing)

    def hear(self, seat, message):
        turn = message.get("turn")
        if message.get("n") != self.number or seat not in self.playing:
            return
        if self.phase == "over":
            if message.get("again") is True:
                self.restart()
        elif self.phase == "play" and type(turn) is int and not self.sides[seat].out:
            side = self.sides[seat]
            if turn == 0:
                side.turn()
                self.sounds.append("tap")
            elif turn == 2:
                self.landed(seat, side.drop())
            elif turn in (1, 3):
                side.slide(2 - turn)
            self.changed.add(seat)

    def landed(self, seat, cleared):
        if cleared is not None:
            self.sounds.append("clear" if cleared else "thud")
        if cleared and cleared > 1 and len(self.playing) == 2:
            other = self.sides[1 - seat]
            other.pushed = min(other.pushed + cleared - 1, 4)

    def tick(self, dt):
        if self.phase == "over":
            return
        if self.phase == "ready":
            self.left -= dt
            if self.left <= 0:
                self.phase = "play"
                self.sounds.append("go")
            return
        for seat in self.playing:
            side = self.sides[seat]
            side.wait -= dt
            if side.wait <= 0 and not side.out:
                self.landed(seat, side.fall())
                self.changed.add(seat)
        standing = [seat for seat in self.playing if not self.sides[seat].out]
        if len(standing) >= len(self.playing) and standing:
            return
        self.phase = "over"
        if len(self.playing) == 2:
            self.winner = standing[0] if standing else None
            if standing:
                self.score[self.winner] += 1
            self.text = f"Player {self.winner + 1} wins!" if standing else "It's a draw!"
            self.sounds.append("win" if standing else "oops")
        else:
            rows = self.sides[self.playing[0]].rows
            self.text = f"{rows} rows. A new best!" if rows > self.best else f"{rows} rows. Best: {self.best}"
            self.sounds.append("win" if rows > self.best else "oops")
            self.best = max(self.best, rows)

    def result(self):
        return self.text

    def phone(self, seat):
        base = {"n": self.number}
        if seat not in self.playing:
            return {**base, "show": "wait", "text": "You can join the next round"}
        if self.phase == "over":
            alone = len(self.playing) == 1
            return {**base, "show": "over", "text": self.text if alone or self.winner is None else "You win!" if seat == self.winner else "So close!"}
        if self.sides[seat].out:
            return {**base, "show": "wait", "text": "Look at the TV"}
        side = "left" if seat == 0 else "right"
        return {**base, "show": "arrows", "labels": ["Turn", "→", "Drop", "←"], "text": "Get ready" if self.phase == "ready" else f"You're on the {side}"}

    def draw(self, screen):
        alone = len(self.playing) == 1
        if self.phase == "ready":
            screen.put("headline", f"{'One player' if alone else 'Two players'}. Starts in {max(1, int(self.left + 0.99))}")
        else:
            screen.put("headline", f"Best: {self.best}" if alone else f"{self.score[0]} : {self.score[1]}")
        for seat in (0, 1):
            side = self.sides[seat]
            screen.put(f"board{seat}", "yes" if seat in self.playing else "")
            screen.put(f"rows{seat}", f"Rows: {side.rows}")
            if seat not in self.changed:
                continue
            # First, so a move made meanwhile is drawn in the next frame.
            self.changed.discard(seat)
            seen = side.seen()
            for y in range(ROWS):
                for x in range(COLUMNS):
                    screen.paint(BOARD[seat] + y * COLUMNS + x, seen.get((x, y), "FFFFF6E9"))
            shape, colour = side.next
            left, top = NEXT_AT[seat]
            for i in range(4):
                x, y = shape[i] if i < len(shape) else (-99, 0)
                screen.move(NEXT[seat] + i, left + x * CELL, top + y * CELL)
                screen.paint(NEXT[seat] + i, colour)

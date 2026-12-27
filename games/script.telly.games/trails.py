"""Light Trails: two riders leave a trail. Hit anything and you're out. First to 5."""
CELL = 24
COLUMNS, ROWS = 80, 39
TOP = 1080 - ROWS * CELL
STEP = 0.075  # seconds per cell
WIN = 5
MOVES = ((0, -1), (1, 0), (0, 1), (-1, 0))  # up, right, down, left
PIECES = 40  # straight pieces per rider: as many as games.xml has images. The oldest one fades.
FIRST = (400, 440)  # their control ids


class Trails:
    def __init__(self):
        self.number, self.sounds = 0, []
        self.restart()

    def restart(self):
        self.score, self.winner = [0, 0], None
        self.next()

    def next(self):
        self.number += 1
        self.phase, self.left, self.text = "ready", 2, "Get ready"
        self.heading, self.turns = [1, 3], [[], []]
        # Each piece is the cells of one straight line, oldest first.
        self.trails = [[[(12, ROWS // 2)]], [[(COLUMNS - 13, ROWS // 2)]]]
        self.slot = [0, 0]  # image of each rider's newest piece
        self.wipe = True

    def hear(self, seat, message):
        if message.get("n") != self.number:
            return
        turn = message.get("turn")
        if self.winner is not None:
            if message.get("again") is True:
                self.restart()
        elif self.phase != "reveal" and type(turn) is int and 0 <= turn < 4 and len(self.turns[seat]) < 3:
            self.turns[seat].append(turn)

    def tick(self, dt):
        if self.winner is not None:
            return
        self.left -= dt
        if self.phase == "ride":
            while self.left <= 0 and self.phase == "ride":
                self.left += STEP
                self.step()
        elif self.left <= 0:
            if self.phase == "ready":
                self.phase, self.left, self.text = "ride", STEP, ""
                self.sounds.append("go")
            elif max(self.score) >= WIN:
                self.winner = self.score.index(max(self.score))
                self.sounds.append("win")
            else:
                self.next()

    def step(self):
        heads = []
        for seat in (0, 1):
            head = self.trails[seat][-1][-1]
            if self.turns[seat]:
                turn = self.turns[seat].pop(0)
                # Only sideways: a turn back would be into your own trail.
                if turn % 2 != self.heading[seat] % 2:
                    self.heading[seat] = turn
                    self.sounds.append("tap")
                    self.trails[seat].append([])
                    self.slot[seat] = (self.slot[seat] + 1) % PIECES
                    if len(self.trails[seat]) > PIECES:
                        self.trails[seat].pop(0)
            dx, dy = MOVES[self.heading[seat]]
            heads.append((head[0] + dx, head[1] + dy))
        taken = {cell for trail in self.trails for piece in trail for cell in piece}
        out = [head in taken or not (0 <= head[0] < COLUMNS and 0 <= head[1] < ROWS) for head in heads]
        if heads[0] == heads[1]:
            out = [True, True]
        for seat in (0, 1):
            if not out[seat]:
                self.trails[seat][-1].append(heads[seat])
        if any(out):
            self.phase, self.left = "reveal", 2.5
            self.sounds.append("oops")
            if all(out):
                self.text = "Both crashed!"
            else:
                seat = out.index(False)
                self.score[seat] += 1
                self.text = f"Point for Player {seat + 1}!"

    def phone(self, seat):
        base = {"n": self.number}
        if self.winner is not None:
            return {**base, "show": "over", "text": "You win!" if seat == self.winner else "So close!"}
        side = "left" if seat == 0 else "right"
        return {**base, "show": "arrows", "text": self.text if self.phase == "reveal" else f"You start on the {side}"}

    def draw(self, screen):
        screen.put("headline", self.text)
        if self.wipe:
            self.wipe = False
            for control in range(FIRST[0], FIRST[1] + PIECES):
                screen.move(control, -100, 0, CELL, CELL)
        for seat in (0, 1):
            # Only the last three can have changed since the frame before.
            for back, piece in enumerate(self.trails[seat][:-4:-1]):
                if piece:
                    xs, ys = (piece[0][0], piece[-1][0]), (piece[0][1], piece[-1][1])
                    slot = FIRST[seat] + (self.slot[seat] - back) % PIECES
                    screen.move(slot, min(xs) * CELL, TOP + min(ys) * CELL, (max(xs) - min(xs) + 1) * CELL, (max(ys) - min(ys) + 1) * CELL)

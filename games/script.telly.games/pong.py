"""Pong, in 1920x1080 screen units. Left is seat 0."""
import random

from room import is_number

WIDTH, HEIGHT = 1920, 1080
PADDLE_W, PADDLE_H, BALL = 28, 220, 32
TOP = 130  # the score line
EDGE = 70  # wall to paddle
SPEED, FASTER, TOP_SPEED = 850, 1.06, 1700
WIN = 7


class Pong:
    def __init__(self):
        self.sounds = []
        self.restart()

    def restart(self):
        self.score = [0, 0]
        self.paddles = [(TOP + HEIGHT - PADDLE_H) / 2] * 2
        self.winner = None
        self.serve(random.choice((-1, 1)))

    def serve(self, side):
        self.x, self.y = (WIDTH - BALL) / 2, (TOP + HEIGHT - BALL) / 2
        self.vx, self.vy = side * SPEED, random.uniform(-350, 350)
        self.wait = 1.5

    def hear(self, seat, message):
        y = message.get("y")
        if is_number(y):
            self.paddles[seat] = TOP + min(max(y, 0), 1) * (HEIGHT - TOP - PADDLE_H)
        if self.winner is not None and message.get("again") is True:
            self.restart()

    def phone(self, seat):
        if self.winner is not None:
            return {"show": "over", "text": "You win!" if seat == self.winner else "So close!"}
        return {"show": "paddle", "text": f"{self.score[seat]} : {self.score[1 - seat]}"}

    def tick(self, dt):
        if self.winner is not None:
            return
        if self.wait > 0:
            self.wait -= dt
            return
        before = self.x
        self.x += self.vx * dt
        self.y += self.vy * dt
        low, high = TOP, HEIGHT - BALL
        if self.y < low or self.y > high:
            self.y = min(max(2 * (low if self.y < low else high) - self.y, low), high)
            self.vy = -self.vy
            self.sounds.append("tap")
        # Compared with where the ball was, so a fast one can't jump over a paddle between two frames.
        left, right = EDGE + PADDLE_W, WIDTH - EDGE - PADDLE_W - BALL
        if self.vx < 0 and before >= left > self.x:
            self.bounce(0, left)
        elif self.vx > 0 and before <= right < self.x:
            self.bounce(1, right)
        if self.x < -BALL or self.x > WIDTH:
            seat = 1 if self.x < 0 else 0
            self.score[seat] += 1
            if self.score[seat] >= WIN:
                self.winner = seat
                self.sounds.append("win")
            else:
                self.sounds.append("point")
                self.serve(1 if seat == 0 else -1)

    def draw(self, screen):
        screen.put("delays", "yes")
        screen.move(202, EDGE, self.paddles[0])
        screen.move(203, WIDTH - EDGE - PADDLE_W, self.paddles[1])
        screen.move(201, self.x, self.y)

    def bounce(self, seat, x):
        top = self.paddles[seat]
        if top - BALL < self.y < top + PADDLE_H:
            off = (self.y + BALL / 2 - top - PADDLE_H / 2) / (PADDLE_H / 2)
            speed = min(abs(self.vx) * FASTER, TOP_SPEED)
            self.x, self.vx, self.vy = x, speed if seat == 0 else -speed, off * speed * 0.8
            self.sounds.append("pop" if seat == 0 else "pip")

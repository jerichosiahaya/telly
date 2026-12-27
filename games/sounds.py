"""Makes the games' sound effects: python3 games/sounds.py   (only needed after changing one)"""
import math
import struct
import wave
from pathlib import Path

RATE = 22050
OUT = Path(__file__).parent / "script.telly.games" / "resources" / "sounds"

# name: loudness, then notes: start and length in seconds, pitch at the start and at the end in Hz
SOUNDS = {
    "pop": (0.5, (0, 0.12, 420, 780)),  # left paddle, or a buzz
    "pip": (0.5, (0, 0.12, 560, 1040)),  # right paddle
    "tap": (0.22, (0, 0.06, 900, 700)),  # wall, or a turn
    "thud": (0.5, (0, 0.16, 330, 150)),  # something lands
    "go": (0.45, (0, 0.1, 660, 660), (0.1, 0.3, 990, 1320)),
    "point": (0.45, (0, 0.14, 784, 784), (0.1, 0.35, 1175, 1175)),
    "clear": (0.4, (0, 0.2, 784, 784), (0.06, 0.2, 988, 988), (0.12, 0.2, 1175, 1175), (0.18, 0.4, 1568, 1568)),
    "oops": (0.45, (0, 0.2, 520, 390), (0.17, 0.4, 390, 200)),
    "win": (0.45, (0, 0.2, 523, 523), (0.12, 0.2, 659, 659), (0.24, 0.2, 784, 784), (0.36, 0.7, 1047, 1047), (0.48, 0.6, 1319, 1319)),
}


def render(loudness, *notes):
    samples = [0.0] * int(RATE * max(start + length for start, length, *_ in notes))
    for start, length, low, high in notes:
        count, turn = int(RATE * length), 0.0
        for i in range(count):
            part = i / count
            turn += math.tau * (low + (high - low) * part) / RATE
            # A soft start and a fade to nothing, so it never clicks. The octave on top gives the toy-piano ring.
            shape = min(1, i / RATE / 0.004) * math.exp(-4 * part) * (1 - part)
            samples[int(RATE * start) + i] += shape * (math.sin(turn) + 0.3 * math.sin(2 * turn))
    top = max(map(abs, samples))
    return [sample / top * loudness for sample in samples]


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for name, sound in SOUNDS.items():
        with wave.open(str(OUT / f"{name}.wav"), "wb") as file:
            file.setparams((1, 2, RATE, 0, "NONE", ""))
            file.writeframes(b"".join(struct.pack("<h", round(sample * 32767)) for sample in render(*sound)))

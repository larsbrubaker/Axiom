#!/usr/bin/env python3
"""Writes the arenas that are ours (axiom/levels), from a few points each.

A cavern is drawn as its outline's bends; this rounds them into rock, roughens it a little the
same way every time, and mirrors it, so that both sides of a game have the same ground.
Usage: python3 scripts/make_arenas.py            (writes them all)
"""
import math
import random
from pathlib import Path

LEVELS = Path(__file__).resolve().parent.parent / "axiom" / "levels"
# A dock's solid outline about its middle, as the original's.
PAD = [(-1.23, -0.15), (-0.81, -0.15), (-0.44, -0.46), (0.42, -0.46), (0.75, -0.15),
       (1.02, -0.15), (1.695, -0.66), (1.695, -1.805), (-1.68, -1.805), (-1.68, -0.66)]
SEAT = 0.51


def curve(points, closed, rough, rng, step=0.8):
    """A smooth line through `points`, bent out of true by up to `rough`; its ends stay put."""
    n = len(points)
    out = []
    for i in range(n if closed else n - 1):
        def at(j):
            return points[(i + j) % n] if closed else points[min(max(i + j, 0), n - 1)]
        a, b, c, d = at(-1), at(0), at(1), at(2)
        bits = max(1, round(math.dist(b, c) / step))
        for k in range(bits):
            t = k / bits
            p = [0.5 * (2 * b[m] + (c[m] - a[m]) * t + (2 * a[m] - 5 * b[m] + 4 * c[m] - d[m]) * t * t
                        + (3 * b[m] - a[m] - 3 * c[m] + d[m]) * t ** 3) for m in (0, 1)]
            if rough and (closed or out):
                p = [v + rng.uniform(-rough, rough) for v in p]
            out.append(p)
    if not closed:
        out.append(list(points[-1]))
    return out


def mirrored(half):
    """A line from the left to the middle, carried on to the right."""
    return half + [[-x, y] for x, y in reversed(half[:-1])]


def words(points):
    return " ".join(f"{x:.2f} {y:.2f}" for x, y in points)


class Level:
    def __init__(self, name, seed):
        self.lines = [f"# {name}: ours, by scripts/make_arenas.py. Metres, y up; arena.rs reads it.",
                      f"name {name}"]
        self.rng = random.Random(seed)

    def put(self, word, *points):
        self.lines.append(f"{word} {words(points)}")

    def cavern(self, ceiling, floor, top, bottom, rough=0.12):
        """Rock over and under, from the left wall to the middle, both ways."""
        for half, y in ((ceiling, top), (floor, bottom)):
            line = mirrored(curve(half, False, rough, self.rng))
            self.put("rock", *line, (line[-1][0], y), (line[0][0], y))

    def rock(self, points, both=False, rough=0.08):
        line = curve(points, True, rough, self.rng, 0.6)
        self.put("rock", *line)
        if both:
            self.put("rock", *[(-x, y) for x, y in line])

    def middle_rock(self, half, rough=0.08):
        """A rock across the middle: its left half from the top round to the bottom."""
        line = curve(half, False, rough, self.rng, 0.6)
        self.put("rock", *line, *[(-x, y) for x, y in reversed(line[1:-1])])

    def dock(self, x, y):
        self.put("pad", (x, y), *[(x + a, y + b) for a, b in PAD])
        self.put("start", (x, y + SEAT))

    def light(self, at, reach, strength, color):
        self.lines.append("light " + " ".join(f"{n:g}" for n in (*at, reach, strength, *color)))

    def write(self, file):
        (LEVELS / f"{file}.arena").write_text("\n".join(self.lines) + "\n")


WARM, COLD, DUSK = (1, 0.55, 0.2), (0.6, 0.84, 0.9), (0.76, 0.6, 0.9)


def twin_furnaces():
    """Capture the flag: a base high in the wall at each end, three ways between them."""
    a = Level("Twin Furnaces", 7)
    a.cavern(
        [[-30, 3.6], [-24.6, 3.8], [-23.4, 5.6], [-21.6, 8], [-18, 9.4], [-14, 9.0], [-10, 10.4],
         [-6, 9.8], [-3, 8.2], [0, 7.6]],
        [[-30, 3.0], [-24.2, 2.4], [-23.6, -1], [-23, -4], [-21.8, -6.6], [-20, -7.4],
         [-16, -7.5], [-12, -7.4], [-9.5, -7.4], [-7, -8.5], [-4, -9.6], [0, -9.9]],
        15, -15)
    # The ends, where roof and floor meet.
    a.rock([[-30, 7], [-25, 6.6], [-24, 4], [-24.4, 1], [-30, 0]], both=True)
    a.rock([[-26, 1.7], [-22.5, 1.5], [-19, 1.2], [-17.4, 0.6], [-18.4, -0.2], [-21, -0.6],
            [-26, -0.5]], both=True)
    a.rock([[-12.4, 3.1], [-10.6, 2.9], [-9.7, 1.4], [-10.3, -0.2], [-11.8, -0.7], [-13.1, 0.4],
            [-13.4, 1.9]], both=True)
    a.middle_rock([[0, 3.2], [-2.6, 2.8], [-4.6, 1.2], [-5.0, -0.8], [-3.6, -2.8], [-1.6, -3.7],
                   [0, -3.4]])
    # In seat order: a side's two ships are every other one.
    for x in (-18.2, 18.2, -14.2, 14.2):
        a.dock(x, -6.1)
    a.put("core", (-20.2, 4.2))
    a.put("core", (20.2, 4.2))
    a.put("via", (0, 5.4))
    a.light((0, -8.6, 1.6), 9, 1.1, WARM)
    a.light((-11.5, -2.5, 2.2), 14, 0.5, COLD)
    a.light((11.5, -2.5, 2.2), 14, 0.5, COLD)
    a.light((0, 6, 2.4), 12, 0.5, DUSK)
    a.write("twin_furnaces")


if __name__ == "__main__":
    twin_furnaces()

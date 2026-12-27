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

    def hall(self, ceiling, floor, top, bottom, rough=0.12):
        """The same with nothing mirrored: both lines run from the left wall to the right one."""
        self.lines_of = [curve(line, False, rough, self.rng) for line in (ceiling, floor)]
        for line, y in zip(self.lines_of, (top, bottom)):
            self.put("rock", *line, (line[-1][0], y), (line[0][0], y))

    def gate(self, x, thick=0.5):
        """A gate across the hall, let into the rock at both ends."""
        def height(line):
            return next(a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])
                        for a, b in zip(line, line[1:]) if a[0] <= x < b[0])
        high, low = (height(line) for line in self.lines_of)
        half = thick / 2
        self.put("gate", (x, (high + low) / 2), (x - half, low - 0.5), (x + half, low - 0.5),
                 (x + half, high + 0.5), (x - half, high + 0.5))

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


def high_court():
    """Basketball: one hoop in the middle, room to shoot from both sides, ledges to bank off."""
    a = Level("High Court", 11)
    a.cavern(
        [[-24, 2], [-18, 3], [-17, 6.4], [-14, 9.2], [-10, 10.6], [-5, 11.4], [0, 11.7]],
        [[-24, 2], [-18.2, 0.6], [-18, -3], [-17, -6.4], [-15, -7.6], [-10, -7.5], [-7, -7.5],
         [-5, -7.7], [-3, -8.8], [0, -9.2]],
        17, -15)
    a.rock([[-19, 0.4], [-15.6, 0.3], [-13.6, -0.3], [-14.2, -1.2], [-16.4, -1.7], [-19, -1.8]],
           both=True)
    a.rock([[-7.8, 6.7], [-6.6, 6.5], [-6.2, 5.6], [-6.9, 4.9], [-8.1, 5.1], [-8.6, 5.9]], both=True)
    for x in (-13.6, 13.6, -9.2, 9.2):
        a.dock(x, -6.1)
    a.put("ball", (0, -5.4))
    a.put("hoop", (0, 3.4))
    a.light((0, -8.2, 1.6), 9, 1.0, WARM)
    a.light((-12, 1.5, 2.2), 13, 0.5, COLD)
    a.light((12, 1.5, 2.2), 13, 0.5, COLD)
    a.light((0, 8.5, 2.4), 11, 0.6, DUSK)
    a.write("high_court")


def the_circle():
    """Sumo: a round hollow, a little bigger than the ring of light that hangs in it."""
    a = Level("The Circle", 5)
    def side(way):
        turns = [math.radians(d) for d in range(180, 89, -15)]
        return [[-24, 0]] + [[11.3 * math.cos(t), way * 11.3 * math.sin(t)] for t in turns]
    a.cavern(side(1), side(-1), 17, -17)
    a.put("circle", (0, 0))
    for at in ((-5, 0), (5, 0), (0, 5), (0, -5)):
        a.put("start", at)
    a.light((-8, -6, 1.8), 11, 0.7, WARM)
    a.light((8, -6, 1.8), 11, 0.7, WARM)
    a.light((0, 8, 2.2), 12, 0.6, DUSK)
    a.write("the_circle")


def powder_keep():
    """Death match: bombs hung in the open, rock to duck behind, a dock in every corner."""
    a = Level("Powder Keep", 23)
    a.cavern(
        [[-27, 1], [-20.6, 2.4], [-19.6, 6], [-16.6, 8.6], [-12, 9.6], [-7, 8.8], [-3.4, 10.0], [0, 10.4]],
        [[-27, 1], [-20.8, -1], [-20.6, -4], [-19.4, -7.0], [-17.8, -7.6], [-13, -7.5], [-9.6, -7.6],
         [-8, -7.5], [-3, -7.6], [-1.6, -8.4], [0, -8.7]],
        16, -14)
    a.rock([[-13.4, 2.8], [-11.6, 2.6], [-10.2, 1.2], [-10.6, -0.4], [-12.2, -1.2], [-14, -0.4],
            [-14.6, 1.2]], both=True)
    a.rock([[-6.6, -1.6], [-4.8, -1.4], [-3.8, -2.4], [-4.8, -3.4], [-6.6, -3.2], [-7.4, -2.4]], both=True)
    a.middle_rock([[0, 5.0], [-1.8, 4.8], [-3.2, 3.9], [-2.6, 3.0], [-1.2, 2.6], [0, 2.5]])
    for x in (-15.6, 15.6, -5.6, 5.6):
        a.dock(x, -6.1)
    a.put("bomb", (-17, 3.4))
    a.put("bomb", (17, 3.4))
    a.put("bomb", (-7.6, 3.4))
    a.put("bomb", (7.6, 3.4))
    a.put("bomb", (-9.6, -4.0))
    a.put("bomb", (9.6, -4.0))
    a.put("big", (0, 0.2))
    a.put("emp", (0, 7.4))
    a.light((0, -7.4, 1.6), 9, 1.1, WARM)
    a.light((-15, 4, 2.2), 12, 0.6, WARM)
    a.light((15, 4, 2.2), 12, 0.6, WARM)
    a.light((0, 8, 2.4), 11, 0.5, COLD)
    a.write("powder_keep")


def glass_harvest():
    """The first mission: four crystals in pockets of a wide cavern, the furnace high on the left."""
    a = Level("Glass Harvest", 31)
    a.hall(
        [[-27, 4], [-20.4, 5.2], [-19, 8.4], [-15, 9.8], [-10, 9.2], [-5, 7.4], [0, 7.8], [5, 9.6],
         [10, 10.2], [15, 8.8], [19, 9.4], [22.4, 7.6], [23.4, 4], [30, 3]],
        [[-27, 0], [-20.6, -0.8], [-20, -4], [-18.6, -7], [-16.6, -7.6], [-8, -7.5], [-1, -7.5], [2, -8.4],
         [6, -10], [10, -10.4], [14, -8.8], [18, -7.8], [21.6, -6], [23.2, -2], [30, 0]],
        16, -16)
    # The furnace's ledge.
    a.rock([[-24, 0.9], [-20, 0.8], [-16.4, 0.7], [-14.6, 0.2], [-15, -0.7], [-18, -1.3], [-24, -1.4]])
    a.rock([[-4, 1.8], [-1, 2.2], [2, 1.4], [3, 0.2], [1.4, -1], [-1.8, -1.4], [-4.6, -0.8], [-5.4, 0.6]])
    a.rock([[10.6, 1.0], [13, 1.4], [15.4, 0.6], [15.8, -0.8], [13.8, -1.8], [11.2, -1.6], [10, -0.4]])
    for x in (-15.0, -11.0, -7.0, -3.0):
        a.dock(x, -6.1)
    a.put("drop", (-17.4, 4.1))
    a.put("crystal", (-1.0, 5.0))
    a.put("crystal", (7.6, 6.6))
    a.put("crystal", (8.4, -7.0))
    a.put("crystal", (19.6, 2.0))
    a.light((8, -8.8, 1.6), 10, 1.0, DUSK)
    a.light((-17, 6, 2.0), 12, 0.7, WARM)
    a.light((-9, -5, 2.2), 12, 0.5, COLD)
    a.light((18, 5, 2.2), 12, 0.6, COLD)
    a.write("glass_harvest")


def knock_knock():
    """A long gallery with four gates across it, and a ram to break them with."""
    a = Level("Knock Knock", 37)
    a.hall(
        [[-42, 3], [-35.4, 3.4], [-34, 6], [-30, 7.4], [-24, 6.6], [-18, 4.4], [-12, 3.6], [-6, 4.8],
         [0, 6.6], [6, 6.2], [12, 4.2], [18, 4.0], [24, 5.6], [30, 6.0], [33, 4.2], [40, 3]],
        [[-42, -2], [-35.6, -3], [-34.6, -6.6], [-32.8, -7.6], [-26, -7.5], [-18, -7.5], [-14.5, -6.6],
         [-10, -4.6], [-5, -4.0], [0, -4.4], [6, -6.0], [12, -6.8], [18, -6.4], [24, -4.8], [30, -4.4],
         [33.4, -2.6], [40, 0]],
        14, -15)
    for x in (-32.0, -28.0, -24.0, -20.0):
        a.dock(x, -6.1)
    a.put("ram", (-18.6, -0.6))
    for x in (-11.5, 1.0, 13.5, 26.0):
        a.gate(x)
    a.light((-26, -4, 2.2), 13, 0.5, COLD)
    a.light((-5, -2.8, 1.6), 9, 1.0, WARM)
    a.light((8, -4.6, 1.6), 9, 1.0, WARM)
    a.light((20, -5, 1.6), 9, 1.0, WARM)
    a.light((30, 2, 2.0), 9, 1.0, DUSK)
    a.write("knock_knock")


def hot_rain():
    """Embers from five vents in a high roof, and the cooler in the middle of the floor."""
    a = Level("Hot Rain", 41)
    a.cavern(
        [[-24, 2], [-18, 4], [-17, 8], [-14, 10.8], [-9, 11.6], [-4, 11.2], [0, 11.8]],
        [[-24, 2], [-18, 0], [-17.6, -4], [-16.8, -6.8], [-15, -7.6], [-10, -7.5], [-6, -7.5], [-4.4, -7.4],
         [-2.6, -7.0], [0, -6.9]],
        18, -14)
    a.rock([[-9, 1.2], [-7.4, 1.0], [-6.6, 0], [-7.6, -0.9], [-9.4, -0.8], [-10, 0.3]], both=True)
    for x in (-13.4, 13.4, -9.4, 9.4):
        a.dock(x, -6.1)
    a.put("drop", (0, -3.6))
    for at in ((-5, 9.6), (11.5, 8.8), (0, 9.8), (-12, 8.8), (5, 9.6)):
        a.put("vent", at)
    a.light((0, -4.5, 1.8), 10, 0.9, COLD)
    a.light((-12, 6, 2.2), 13, 0.6, WARM)
    a.light((12, 6, 2.2), 13, 0.6, WARM)
    a.light((0, 8, 2.4), 12, 0.6, WARM)
    a.write("hot_rain")


if __name__ == "__main__":
    twin_furnaces()
    high_court()
    the_circle()
    powder_keep()
    glass_harvest()
    knock_knock()
    hot_rain()

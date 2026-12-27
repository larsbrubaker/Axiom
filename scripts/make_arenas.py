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

    def wall(self, points, x, rough=0.12):
        """A wall of a shaft, its face from the bottom up, solid as far as `x`."""
        line = curve(points, False, rough, self.rng)
        self.put("rock", *line, (x, line[-1][1]), (x, line[0][1]))

    def docks(self, *xs):
        for x in xs:
            self.dock(x, -6.1)

    def many(self, word, *places):
        for at in places:
            self.put(word, at)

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


def something_stirs():
    """Crystals round two islands, and what sleeps between them."""
    a = Level("Something Stirs", 43)
    a.hall(
        [[-30, 4], [-23, 5.4], [-21, 8.6], [-16, 9.6], [-10, 8.6], [-4, 9.4], [2, 10.4], [8, 9.4],
         [14, 8.2], [20, 9], [24.6, 7], [26, 3], [33, 2]],
        [[-30, -1], [-23, -1.6], [-22, -5], [-20.4, -7.2], [-19, -7.6], [-10, -7.5], [-3, -7.5],
         [0, -8.6], [5, -11], [10, -11.6], [15, -10], [20, -8], [24, -5], [26, -1], [33, 0]],
        17, -17)
    a.rock([[-27, 1], [-22, 0.9], [-18.6, 0.8], [-16.8, 0.3], [-17.2, -0.6], [-20, -1.2], [-27, -1.3]])
    a.rock([[-3, 2.6], [0, 3.2], [3, 2.4], [4, 1], [2.4, -0.4], [-1, -0.8], [-3.8, 0.2]])
    a.rock([[10, 3], [12.6, 3.4], [15, 2.2], [15.2, 0.6], [13, -0.4], [10.6, 0], [9.4, 1.4]])
    a.docks(-16.8, -13.0, -9.2, -5.4)
    a.put("drop", (-19.6, 4.2))
    a.many("crystal", (0.5, 6.6), (8.8, -8.6), (21.6, 4.0), (17.4, -6.0))
    a.put("boctopus", (8.0, -3.6))
    a.light((-19, 6, 2.0), 12, 0.7, WARM)
    a.light((-10, -5, 2.2), 12, 0.5, COLD)
    a.light((8, -9.6, 1.6), 10, 0.9, DUSK)
    a.light((20, 5, 2.2), 11, 0.5, COLD)
    a.write("something_stirs")


def lights_out():
    """A dead lamp in every corner, the cells for them in the middle of the roof."""
    a = Level("Lights Out", 47)
    a.cavern(
        [[-28, 3], [-22, 4.4], [-20.6, 8], [-16, 10], [-10, 9], [-5, 10], [0, 10.6]],
        [[-28, -1], [-22.4, -2], [-21.6, -5.6], [-20, -8], [-16, -9], [-12, -8], [-9.6, -7.5], [-6, -7.5],
         [0, -7.5]],
        17, -15)
    a.rock([[-12, 3], [-9.6, 3.4], [-7.6, 2.2], [-7.8, 0.6], [-10, -0.4], [-12.6, 0.4], [-13.2, 1.8]],
           both=True)
    a.middle_rock([[0, 1.6], [-2, 1.4], [-3.4, 0.4], [-2.6, -0.8], [0, -1.2]])
    a.docks(-7.2, 7.2, -2.4, 2.4)
    a.many("cell", (-3.6, 5.6), (3.6, 5.6), (-1.3, 7.4), (1.3, 7.4))
    a.many("socket", (-18.4, 5.4), (18.4, 5.4), (-17.4, -5.6), (17.4, -5.6))
    a.light((0, 6.6, 2.2), 11, 0.7, WARM)
    a.light((0, -5.6, 2.2), 10, 0.4, COLD)
    a.write("lights_out")


def short_fuse():
    """A gallery that dips and climbs, three gates across it, and more charges past the first."""
    a = Level("Short Fuse", 53)
    a.hall(
        [[-36, 3], [-29.4, 3.4], [-28, 6.4], [-23, 7.4], [-17, 5.8], [-12, 3.2], [-6, 0.6], [0, -0.2],
         [5, 2], [9, 7.4], [14, 10.4], [20, 9.6], [25, 6], [30, 3.6], [35, 4.0], [38, 1], [46, 0]],
        [[-36, -2], [-29.6, -3], [-28.6, -6.6], [-26.8, -7.6], [-20, -7.5], [-11.4, -7.5], [-8, -8.6],
         [-2, -9.4], [3, -8.4], [7, -4], [11, 0.6], [15, 2.2], [20, 0.8], [25, -3.4], [31, -5.4],
         [35, -4.6], [38, -2], [46, -1]],
        17, -16)
    a.docks(-25.4, -21.8, -18.2, -14.6)
    a.many("charge", (-15.0, -0.6), (3.6, -3.4))
    for x in (-1.0, 14.6, 29.0):
        a.gate(x)
    a.light((-20, -4, 2.2), 13, 0.6, COLD)
    a.light((-4, -7.6, 1.6), 10, 1.0, WARM)
    a.light((9, 2, 2.0), 10, 0.9, WARM)
    a.light((22, 4, 2.0), 11, 0.9, WARM)
    a.light((34, -1, 2.0), 9, 0.9, DUSK)
    a.write("short_fuse")


def lamplighter():
    """Two loops round five islands, a beacon in every bend."""
    a = Level("Lamplighter", 59)
    a.hall(
        [[-32, 4], [-26, 5], [-24, 9], [-18, 11], [-11, 10], [-5, 11.4], [2, 10.4], [9, 11.6], [16, 10.4],
         [22, 11], [26.6, 8], [28, 3], [35, 2]],
        [[-32, 0], [-26, -1], [-25, -5], [-23, -7.2], [-21, -7.6], [-13, -7.5], [-6, -7.5], [-4, -9],
         [1, -12], [7, -12.6], [13, -11], [18, -12], [23, -9.6], [27, -4], [35, 0]],
        18, -18)
    a.rock([[-19, 3.6], [-16, 4], [-13.4, 2.8], [-13.6, 1], [-16.4, 0.2], [-19.4, 1.4]])
    a.rock([[-7, 6], [-4.4, 6.2], [-3, 4.4], [-3.8, 0.4], [-5.6, -1.2], [-7.4, 0.6], [-8, 3.6]])
    a.rock([[2.6, 2], [6, 2.6], [9.6, 1.6], [10, 0], [7, -1], [3, -0.4]])
    a.rock([[3, -5.4], [6, -5], [8, -6.4], [6.4, -8], [3.6, -7.8]])
    a.rock([[14, 6.4], [16.6, 6.6], [17.6, 3], [17, -1.4], [15, -2.2], [13.6, 1]])
    a.docks(-20.0, -16.2, -12.4, -8.6)
    a.many("beacon", (-22, 6.0), (-16, 7.4), (-10.6, 1.6), (-5.6, 8.8), (5.6, 6.8), (0.0, -3.4),
           (5.4, -10.4), (12, -5), (21.0, -6.4), (23.4, 4.0))
    a.light((-18, -4, 2.2), 13, 0.6, COLD)
    a.light((-14, 8, 2.2), 12, 0.6, DUSK)
    a.light((5, -9, 1.8), 11, 0.8, WARM)
    a.light((20, 6, 2.2), 13, 0.7, WARM)
    a.write("lamplighter")


def night_shift():
    """Embers over a wide floor, the cooler on a ledge in the middle, and company."""
    a = Level("Night Shift", 61)
    a.hall(
        [[-28, 4], [-22, 6], [-20.4, 10], [-15, 12], [-8, 11.6], [-1, 12.4], [6, 11.8], [13, 12.2],
         [19, 10], [21, 6], [28, 4]],
        [[-28, 0], [-22, -1], [-21, -4.6], [-19, -7.2], [-17.4, -7.6], [-10, -7.5], [-1, -7.5], [2, -8.2],
         [8, -9], [14, -8.4], [19, -6], [21.6, -1], [28, 0]],
        18, -15)
    a.rock([[-2.4, -1.6], [0, -1.2], [2.6, -1.6], [3.2, -2.6], [1.4, -3.4], [-1.4, -3.4], [-3.0, -2.6]])
    a.docks(-15.2, -11.4, -7.6, -3.8)
    a.put("drop", (0, 1.8))
    a.many("vent", (-6.0, 9.8), (6.6, 9.8), (-11.4, 10.0), (2.6, 10.4), (11.8, 10.2))
    a.put("boctopus", (14.4, -4.4))
    a.light((0, 1, 1.8), 10, 0.9, COLD)
    a.light((-13, 6, 2.2), 13, 0.6, WARM)
    a.light((13, 6, 2.2), 13, 0.6, WARM)
    a.light((13, -6.4, 1.8), 10, 0.7, DUSK)
    a.write("night_shift")


def break_in():
    """The furnace by the docks, the crystals behind two gates, and a ram for those."""
    a = Level("Break In", 67)
    a.hall(
        [[-34, 3], [-27.4, 3.6], [-26, 7], [-21, 8.6], [-14, 8], [-8, 5], [-3, 3.4], [2, 4.6], [7, 7.4],
         [13, 7], [17, 4.4], [21, 4], [26, 6.6], [31, 7.6], [35, 5], [37, 2], [44, 1]],
        [[-34, -1], [-27.6, -1.8], [-26.6, -5.4], [-24.8, -7.4], [-23, -7.6], [-16, -7.5], [-7.8, -7.5],
         [-5, -5.6], [-1, -4.2], [4, -6], [9, -7.4], [14, -6], [18, -4], [22, -4.4], [27, -7], [32, -6.4],
         [36, -3], [44, -1]],
        15, -15)
    a.rock([[-31, 1.2], [-26, 1.1], [-23, 1], [-21.4, 0.4], [-21.8, -0.5], [-24.6, -1.1], [-31, -1.2]])
    a.docks(-20.6, -17.0, -13.4, -9.8)
    a.put("drop", (-23.6, 4.4))
    a.put("ram", (-9.6, 0.4))
    a.many("crystal", (9.0, 1.6), (27.6, 1.0), (32.8, -1.0))
    for x in (-2.0, 19.4):
        a.gate(x)
    a.light((-23, 6, 2.0), 12, 0.7, WARM)
    a.light((-14, -5, 2.2), 12, 0.5, COLD)
    a.light((8, -5.6, 1.6), 11, 0.9, DUSK)
    a.light((30, -4.6, 1.6), 11, 0.9, DUSK)
    a.write("break_in")


def pest_control():
    """Two of them, two rams, and room to throw."""
    a = Level("Pest Control", 71)
    a.cavern(
        [[-27, 3], [-21, 4], [-19.6, 8], [-15, 10.4], [-8, 9.8], [0, 11]],
        [[-27, -1], [-21, -2], [-20, -6], [-18.4, -7.4], [-16.8, -7.6], [-12, -7.5], [-8.2, -7.5], [-5, -8.6],
         [0, -9.4]],
        17, -15)
    a.rock([[-10.6, 3], [-8.4, 3.2], [-7, 1.8], [-7.6, 0.2], [-10, -0.2], [-11.6, 1.4]], both=True)
    a.docks(-14.4, 14.4, -10.4, 10.4)
    a.many("ram", (-15.6, 1.4), (15.6, 1.4))
    a.many("boctopus", (-2.6, 7.0), (2.6, -4.8))
    a.light((0, -7.8, 1.6), 10, 1.0, DUSK)
    a.light((-15, 5, 2.2), 13, 0.6, WARM)
    a.light((15, 5, 2.2), 13, 0.6, WARM)
    a.light((0, 8, 2.2), 11, 0.6, COLD)
    a.write("pest_control")


def the_nest():
    """Five dead lamps in the dark, and the way to most of them past what lives there."""
    a = Level("The Nest", 73)
    a.hall(
        [[-32, 3], [-25.4, 4], [-24, 7.6], [-18, 9.4], [-11, 8.4], [-5, 9.6], [1, 11.4], [8, 10.4],
         [15, 11.4], [21, 10], [25, 6.6], [26.6, 2], [34, 1]],
        [[-32, -1], [-25.6, -2], [-24.6, -5.6], [-23, -7.4], [-21.8, -7.6], [-14, -7.5], [-7.4, -7.5],
         [-4, -9], [1, -12], [7, -13], [13, -12.4], [19, -11], [24, -7], [26.6, -2], [34, -1]],
        18, -19)
    a.rock([[-4, 4], [-1.4, 4.4], [0.6, 3], [0.2, 0.6], [-2.4, -0.4], [-4.6, 1]])
    a.rock([[6, 5.6], [9, 6], [11.4, 4.4], [11, 2], [8, 1], [5.6, 2.8]])
    a.rock([[3, -5], [6, -4.4], [8.4, -5.6], [7.6, -7.6], [4.4, -8], [2.6, -6.8]])
    a.rock([[15.6, -1], [18.4, -0.6], [20.2, -2.4], [18.8, -4.4], [16, -4.2], [14.6, -2.6]])
    a.docks(-20.4, -16.8, -13.2, -9.6)
    a.many("cell", (-19.6, 3.0), (-16.4, 4.6), (-13.2, 3.0), (-18.0, 0.0), (-14.8, 0.0))
    a.many("socket", (2.8, 8.0), (14.4, 8.0), (22.6, 3.6), (0.6, -8.4), (13.0, -9.0))
    a.many("boctopus", (4.0, -1.8), (12.4, -4.0))
    a.light((-16, 3, 2.2), 12, 0.7, WARM)
    a.light((-15, -5, 2.2), 11, 0.4, COLD)
    a.light((8, -2, 1.8), 9, 0.4, DUSK)
    a.write("the_nest")


def the_heart():
    """The last: the heart at the bottom of a shaft, the furnace at its top, three shelves between."""
    a = Level("The Heart", 79)
    a.put("rock", *curve([[-24, -7.2], [-13.6, -7.5], [-12, -7.5], [2, -7.5], [6, -8.6], [10, -9], [14, -8],
                          [24, -7]], False, 0.12, a.rng), (24, -16), (-24, -16))
    a.wall([[-13.4, -9], [-13.8, -3], [-11, 1.4], [-4, 4.4], [2, 5.4], [3.2, 6.6], [1.6, 7.8], [-5, 9],
            [-11.6, 11.4], [-13, 15], [-11.4, 19], [-4, 22.4], [2, 23.6], [3.4, 24.8], [1.6, 26], [-6, 27],
            [-12, 29.4], [-13, 33], [-12.4, 38]], -26)
    a.wall([[14, -10], [14.4, -3], [13, 4], [13.2, 9], [10, 12.2], [3, 14], [-1.6, 15], [-2.8, 16.2],
            [-1.2, 17.4], [5, 18.4], [11, 20.6], [13, 24], [12.4, 29], [13, 38]], 26)
    a.put("rock", *curve([[-24, 36], [-12, 35], [-4, 34.4], [4, 34.8], [13, 35], [24, 36]], False, 0.12,
                         a.rng), (24, 46), (-24, 46))
    a.docks(-10.6, -7.0, -3.4, 0.2)
    a.put("heart", (9.6, -5.2))
    a.put("drop", (-5.6, 31.0))
    a.many("boctopus", (-7.6, 16.8), (8.2, 25.6))
    a.light((9.6, -6.6, 1.6), 10, 1.1, WARM)
    a.light((-7, -5, 2.2), 11, 0.5, COLD)
    a.light((7, 9.6, 2.0), 11, 0.7, COLD)
    a.light((8, 26, 2.0), 11, 0.7, DUSK)
    a.light((-7, 17, 2.0), 11, 0.7, DUSK)
    a.light((-5, 31, 2.0), 13, 0.9, WARM)
    a.write("the_heart")


if __name__ == "__main__":
    for make in (twin_furnaces, high_court, the_circle, powder_keep, glass_harvest, knock_knock, hot_rain,
                 something_stirs, lights_out, short_fuse, lamplighter, night_shift, break_in, pest_control,
                 the_nest, the_heart):
        make()

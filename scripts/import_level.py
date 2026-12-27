#!/usr/bin/env python3
"""Turns an original Hailey level into one of ours (axiom/levels), reading the original only.

The original is brace-structured text in pixels with y down; ours is a line a thing in metres
(100 pixels) with y up, about the middle of the original's full view. `axiom/src/arena.rs` reads
it and says what each line means.
Usage: python3 -I scripts/import_level.py KeepAway_400.PlayfieldLayout "The Round One" > out
"""
import re
import sys


def read(lines):
    """The file as nested lists of (key, value, children)."""
    root, stack, last = [], [], None
    here = root
    for raw in lines:
        line = raw.strip()
        if line == "{":
            stack.append(here)
            here = last[2] if last else root
        elif line == "}":
            here = stack.pop()
        elif line:
            key, _, value = line.partition("=")
            last = (key, value, [])
            here.append(last)
    return root


def walk(items):
    for item in items:
        yield item
        yield from walk(item[2])


def get(item, key, default=None):
    return next((v for k, v, _ in item[2] if k == key), default)


def numbers(text):
    return [float(n) for n in re.findall(r"-?\d+(?:\.\d+)?", text)]


def main(path, name):
    with open(path, encoding="latin-1") as f:
        things = list(walk(read(f)))
    view = next((t for t in things if t[1] == "CPropFullViewCenter"), None)
    middle = numbers(get(view, "Initial Position")) if view else [-2700.0, 2000.0]

    def place(x, y):
        return f"{(x - middle[0]) / 100:g} {(middle[1] - y) / 100:g}"

    def outline(t):
        (x, y), flat = numbers(get(t, "Initial Position")), numbers(get(t, "Polygon"))
        points = [(x + a, y + b) for a, b in zip(flat[::2], flat[1::2])]
        if points[0] == points[-1]:
            points.pop()
        return " ".join(place(*p) for p in points)

    print(f"name {name}")
    for t in things:
        at = get(t, "Initial Position")
        x, y = numbers(at) if at else (0, 0)
        if t[1] == "CPropPhysicsStaticBlock":
            w, h = float(get(t, "Width")) / 2, float(get(t, "Height")) / 2
            corners = [(x - w, y - h), (x + w, y - h), (x + w, y + h), (x - w, y + h)]
            print("rock", " ".join(place(*c) for c in corners))
        elif t[1] == "CPropPhysicsStaticPolygon":
            meshes = [v for k, v, _ in walk(t[2]) if k == "Mesh"]
            if any(m.startswith("HOLDER/") for m in meshes):
                print("pad", place(x, y), outline(t))
            elif any(m.startswith("HoloProjector/") for m in meshes):
                print("lamp", place(x, y), outline(t))
            else:
                print("rock", outline(t))
        elif t[1] == "CPropLight":
            color = [n / 255 for n in numbers(get(t, "Color"))[:3]]
            print("light", place(x, y), f"{-float(get(t, 'Z Position', 0)) / 100:g}",
                  f"{float(get(t, 'Range')) / 100:g}", get(t, "Intensity"),
                  " ".join(f"{c:.3g}" for c in color))
        elif t[1] == "CPropPolygonReactiveZone":
            print("zone", outline(t))
        elif t[1] == "CPropTemplateInstancer":
            what = get(t, "Prop Template")
            if "Player" in what:
                print("start", place(x, y))
            elif "Ball" in what:
                print("ball", place(x, y))
        elif t[1] == "CPropStaticMesh" and any(
                k == "Mesh" and "Ring" in v for k, v, _ in walk(t[2])):
            print("ring", place(x, y))


if __name__ == "__main__":
    main(*sys.argv[1:3])

"""Draws rush_mh1_gobos/gobo1_1 … gobo1_7.png: the RUSH MH 1's rotating gobo wheel.

Redrawn as plain shapes after a screenshot Moriz sent of the wheel (27 Dec 2026).
White = light. Units: the gobo's radius is 1, x to the right, y down.
Needs Pillow. Then rebuild the .gdtf (make_rush_mh1_profile_plus_gdtf.py).
"""
import math, os, random
from PIL import Image, ImageDraw

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "rush_mh1_gobos")
SIZE, FINE = 256, 8
C, R = SIZE * FINE / 2, SIZE * FINE / 2 * 0.95


def gobo(n, draw):
    im = Image.new("L", (SIZE * FINE, SIZE * FINE), 0)
    draw(ImageDraw.Draw(im))
    im.resize((SIZE, SIZE), Image.LANCZOS).save(os.path.join(OUT, f"gobo1_{n}.png"), optimize=True)


def poly(d, pts, fill=255):
    d.polygon([(C + x * R, C + y * R) for x, y in pts], fill=fill)


def rect(d, x0, y0, x1, y1, fill=255):
    poly(d, [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], fill)


def arc(cx, cy, r, a, b, n=80):
    """Points on a circle from angle a to b (degrees, clockwise from the right)."""
    return [(cx + r * math.cos(math.radians(a + (b - a) * i / n)), cy + r * math.sin(math.radians(a + (b - a) * i / n))) for i in range(n + 1)]


def bend(p, q, sag, n=60):
    """An arc from p to q, `sag` to the left of the way there (negative: right)."""
    (x0, y0), (x1, y1) = p, q
    c = math.dist(p, q)
    r = (c * c / 4 + sag * sag) / (2 * abs(sag))
    nx, ny = (y1 - y0) / c * math.copysign(1, sag), -(x1 - x0) / c * math.copysign(1, sag)
    cx, cy = (x0 + x1) / 2 - nx * (r - abs(sag)), (y0 + y1) / 2 - ny * (r - abs(sag))
    a, b = math.atan2(y0 - cy, x0 - cx), math.atan2(y1 - cy, x1 - cx)
    b += 2 * math.pi * round((a - b) / (2 * math.pi))
    return [(cx + r * math.cos(a + (b - a) * i / n), cy + r * math.sin(a + (b - a) * i / n)) for i in range(n + 1)]


def dots(d):
    """A ball of dots: smaller and closer towards the rim. Our own arrangement."""
    rnd = random.Random(7)
    put = []

    def ball(count, size, gap):
        for _ in range(count * 60):
            if count <= 0:
                return
            # Even over half a ball, seen from the front.
            z, a = rnd.random(), rnd.random() * 2 * math.pi
            r = math.sqrt(1 - z * z)
            p = (r * math.cos(a), r * math.sin(a), z)
            if any(math.dist(p, q) < gap + g for q, g in put):
                continue
            put.append((p, gap * 0.5))
            x, y, s = p[0] * 0.95, p[1] * 0.95, size * rnd.uniform(0.8, 1.15)
            flat = max(0.4, z)  # dots lean away at the rim
            poly(d, [(x + u * s * flat * math.cos(a) - v * s * math.sin(a), y + u * s * flat * math.sin(a) + v * s * math.cos(a)) for u, v in arc(0, 0, 1, 0, 360, 20)])
            count -= 1

    ball(48, 0.034, 0.16)
    ball(130, 0.021, 0.06)
    ball(620, 0.0125, 0.034)


def dashes(d):
    lines = [
        (-0.72, [(-0.47, -0.07), (-0.02, 0.15), (0.20, 0.45)]),
        (-0.60, [(-0.43, -0.23), (-0.07, 0.51)]),
        (-0.47, [(-0.57, -0.28), (-0.24, -0.15), (-0.11, 0.09), (0.13, 0.36), (0.45, 0.65)]),
        (-0.33, [(-0.53, -0.45), (-0.41, -0.35), (-0.25, -0.16), (-0.12, 0.39), (0.45, 0.61)]),
        (-0.20, [(-0.76, -0.64), (-0.51, 0.48), (0.56, 0.64)]),
        (-0.07, [(-0.71, -0.23), (-0.15, -0.07), (0.05, 0.17), (0.28, 0.37), (0.43, 0.68)]),
        (0.05, [(-0.65, -0.57), (-0.49, -0.37), (-0.28, 0.52)]),
        (0.18, [(-0.76, -0.49), (-0.39, -0.16), (-0.13, 0.36), (0.39, 0.48), (0.56, 0.64)]),
        (0.30, [(-0.60, 0.04), (0.17, 0.51)]),
        (0.42, [(-0.45, -0.31), (-0.24, -0.12), (-0.07, 0.15), (0.17, 0.25), (0.27, 0.36), (0.43, 0.56)]),
        (0.54, [(-0.29, -0.09), (0.07, 0.37)]),
        (0.66, [(-0.45, -0.08), (-0.04, 0.07), (0.09, 0.20), (0.25, 0.49)]),
    ]
    for x, parts in lines:
        for a, b in parts:
            rect(d, x - 0.02, a, x + 0.02, b)


def rays(d):
    """Half a fan: five rays, the outer two flat along the middle."""
    r = 0.745
    for a, b in ((0, 19), (39, 60), (80, 100), (120, 141), (161, 180)):
        poly(d, [(0, 0.02)] + [(x, y + 0.02) for x, y in arc(0, 0, r, a, b)])


def hooks(d):
    """Two hooks: a straight bar at the middle, then a sickle that ends in a point."""
    for s in (1, -1):
        tip = (0.835, -0.09)
        pts = [(-0.045, -0.81)] + bend((0.03, -0.815), tip, 0.215) + bend(tip, (0.075, -0.645), -0.155) + [(0.075, -0.11), (-0.045, -0.11)]
        poly(d, [(x * s, y * s) for x, y in pts])


def swirl(d):
    """Two blades that meet in the middle."""
    a, b = (0.015, -0.855), (0.84, -0.015)
    for s in (1, -1):
        blade = bend(a, b, 0.215) + bend(b, (0.075, 0.07), -0.145) + bend((-0.075, -0.07), a, -0.17)
        poly(d, [(x * s, y * s) for x, y in blade])


def diamond(d):
    t, q, g = 0.795, 0.395, 0.013
    poly(d, [(0, -t), (t, 0), (0, t), (-t, 0)])
    rect(d, -q, -q, q, q, 0)
    rect(d, -g, -1, g, 1, 0)
    rect(d, -1, -g, 1, g, 0)


def bar(d):
    rect(d, -0.8, -0.135, 0.8, 0.135)


if __name__ == "__main__":
    for n, f in enumerate((dots, dashes, rays, hooks, swirl, diamond, bar), 1):
        gobo(n, f)

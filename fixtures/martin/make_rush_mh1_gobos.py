"""Draws the RUSH MH 1 Profile Plus gobos into rush_mh1_gobos/.

Simple shapes redrawn by eye from how grandMA3 shows the wheels; the stars
(wheel 1, gobo 1) are scattered at random, not copied dot by dot.
Units: the plate's centre is 0, 0 and its radius 1; y points down.
"""
import math, os, random
from PIL import Image, ImageDraw

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "rush_mh1_gobos")
SIZE, FINE = 256, 4
N = SIZE * FINE
BLACK, LIGHT = 0, 255


def px(v):
    return (v + 1) * N / 2


class Plate:
    def __init__(self):
        self.img = Image.new("L", (N, N), BLACK)
        self.draw = ImageDraw.Draw(self.img)

    def disc(self, x, y, r, fill=LIGHT):
        self.draw.ellipse([px(x - r), px(y - r), px(x + r), px(y + r)], fill=fill)

    def box(self, x0, y0, x1, y1, fill=LIGHT):
        self.draw.rectangle([px(x0), px(y0), px(x1), px(y1)], fill=fill)

    def shape(self, points, fill=LIGHT):
        self.draw.polygon([(px(x), px(y)) for x, y in points], fill=fill)

    def save(self, name):
        # Light outside the round plate, like the other pictures here.
        rim = Image.new("L", (N, N), 0)
        ImageDraw.Draw(rim).ellipse([0, 0, N - 1, N - 1], fill=255)
        out = Image.composite(self.img, Image.new("L", (N, N), LIGHT), rim)
        out.resize((SIZE, SIZE), Image.LANCZOS).convert("RGB").save(os.path.join(OUT, name + ".png"))


def stars():
    p, rnd, dots = Plate(), random.Random(1), []
    for count, r, gap in ((38, 0.033, 0.2), (620, 0.0135, 0.052)):
        placed = tries = 0
        while placed < count and tries < 60000:
            tries += 1
            a, d = rnd.uniform(0, 2 * math.pi), 0.94 * math.sqrt(rnd.random())
            x, y = d * math.cos(a), d * math.sin(a)
            if all(math.hypot(x - u, y - v) > max(gap if r == s else 0, r + s + 0.018) for u, v, s in dots):
                dots.append((x, y, r))
                p.disc(x, y, r)
                placed += 1
    return p


def dashes():
    # Per line: x, then where its pieces start and end.
    lines = [
        (-.717, (-.47, -.08), (0, .14), (.2, .455)),
        (-.6, (-.44, -.23), (-.065, .51)),
        (-.455, (-.57, -.28), (-.23, -.16), (-.11, .065), (.14, .43), (.46, .66)),
        (-.32, (-.535, -.47), (-.44, -.35), (-.255, -.19), (-.12, .025), (.075, .385), (.455, .61)),
        (-.187, (-.76, -.65), (-.5, -.11), (.025, .48), (.555, .64)),
        (-.064, (-.71, -.235), (-.12, .025), (.065, .135), (.2, .33), (.365, .4), (.435, .675)),
        (.053, (-.65, -.59), (-.5, -.375), (-.283, .51)),
        (.176, (-.76, -.51), (-.385, -.11), (.065, .33), (.395, .48), (.555, .64)),
        (.3, (-.6, .03), (.175, .5)),
        (.42, (-.45, -.32), (-.265, -.19), (-.12, .025), (.08, .135), (.17, .265), (.295, .365), (.415, .555)),
        (.535, (-.295, -.095), (.065, .365)),
        (.663, (-.465, -.16), (-.12, -.055), (-.02, .055), (.095, .2), (.255, .5)),
    ]
    p = Plate()
    for x, *pieces in lines:
        for a, b in pieces:
            p.box(x - .018, a, x + .018, b)
    return p


def half_rays():
    p = Plate()
    for a in range(0, 180, 40):
        arc = [math.radians(a + k) for k in range(21)]
        p.shape([(0, 0)] + [(.742 * math.cos(t), .742 * math.sin(t)) for t in arc])
    return p


def twice(half):
    """A shape and the same turned by half a turn."""
    p = Plate()
    p.img.paste(half.img)
    p.img.paste(LIGHT, mask=half.img.rotate(180))
    return p


def hooks():
    p = Plate()
    p.disc(0, -.016, .824)
    p.disc(.027, .15, .824, BLACK)
    p.box(-1, -1, -.055, 1, BLACK)
    p.box(-1, -.07, 1, 1, BLACK)
    p.box(-.055, -.83, .06, -.14)
    return twice(p)


def blades():
    p = Plate()
    p.disc(0, 0, .86)
    for s in (1, -1):
        p.disc(-.43 * s, -.435 * s, .545, BLACK)
    return p


def diamond():
    p = Plate()
    p.shape([(0, -.8), (.8, 0), (0, .8), (-.8, 0)])
    p.box(-.395, -.395, .395, .395, BLACK)
    p.box(-.011, -1, .011, 1, BLACK)
    p.box(-1, -.011, 1, .011, BLACK)
    return p


def bar():
    p = Plate()
    p.box(-.8, -.135, .8, .135)
    return p


# Wheel 2: points on a 500 x 500 grid, 250, 250 is the centre.
def at(points):
    return [((x - 250) / 250, (y - 250) / 250) for x, y in points]


def turned(points, degrees):
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return [(x * c - y * s, x * s + y * c) for x, y in points]


def smooth(points, steps=12):
    """A closed curve through the points (Catmull-Rom)."""
    out, n = [], len(points)
    for i in range(n):
        a, b, c, d = (points[(i + k) % n] for k in (-1, 0, 1, 2))
        for k in range(steps):
            t = k / steps
            out.append(tuple(
                (2 * b[j] + (c[j] - a[j]) * t + (2 * a[j] - 5 * b[j] + 4 * c[j] - d[j]) * t * t
                 + (3 * b[j] - a[j] - 3 * c[j] + d[j]) * t ** 3) / 2 for j in (0, 1)))
    return out


def zigzags():
    p = Plate()
    for line in (
        [(165, 72), (150, 102), (168, 114), (152, 145), (103, 115), (80, 153), (133, 187), (113, 222), (70, 195), (45, 238)],
        [(280, 52), (268, 72), (303, 92), (285, 122), (235, 92), (217, 124), (243, 139), (224, 170), (192, 135), (174, 165), (222, 194), (208, 218)],
        [(378, 90), (367, 110), (348, 98), (331, 126), (369, 150), (347, 188), (288, 150), (270, 180), (320, 210), (302, 240)],
        [(405, 117), (390, 140), (411, 153), (394, 180), (414, 192), (396, 214), (412, 224), (394, 244)],
        [(75, 348), (97, 313), (68, 295), (86, 266), (147, 303), (163, 276), (140, 262)],
        [(125, 410), (141, 384), (111, 366), (128, 339), (182, 372), (200, 343), (183, 332), (202, 300), (230, 317), (247, 290), (215, 270)],
        [(178, 438), (192, 416), (215, 430), (228, 408), (265, 431), (282, 402), (236, 374), (253, 347), (298, 374), (315, 346), (286, 328), (303, 302), (343, 327), (361, 298), (335, 282), (354, 250), (375, 262)],
        [(303, 436), (331, 390), (372, 415), (389, 384), (357, 365), (373, 340), (401, 357), (430, 310), (393, 288), (409, 262), (432, 275), (450, 242)],
    ):
        p.draw.line([(px(x), px(y)) for x, y in at(line)], fill=LIGHT, width=round(.036 * N / 2), joint="curve")
    return p


def pinwheels():
    p = Plate()
    for x, y, r, turn in (
        (190, 88, 45, 50), (270, 65, 27, 10), (128, 132, 42, 65), (265, 148, 55, 5), (360, 115, 52, 0),
        (330, 183, 32, 20), (180, 205, 72, 30), (75, 235, 33, 60), (412, 242, 64, 60), (310, 250, 38, 50),
        (120, 315, 80, 25), (228, 300, 43, 10), (303, 333, 27, 40), (380, 343, 50, 65), (158, 400, 32, 30),
        (240, 405, 62, 55), (322, 412, 30, 50),
    ):
        star = []
        for k in range(4):
            # One bent arm: up its hollow side to the tip and back.
            for d, along in ((-58, .24), (-30, .5), (-13, .76), (0, 1), (-2, .72), (6, .45)):
                a = math.radians(turn + 90 * k + d)
                star.append((r * along * math.cos(a), r * along * math.sin(a)))
        p.shape(at([(x + u, y + v) for u, v in star]))
    return p


def swirl():
    p = Plate()
    for petal in (
        [(230, 132), (245, 90), (285, 60), (335, 58), (380, 85), (402, 130), (393, 165), (372, 176), (352, 160), (350, 125), (330, 97), (295, 85), (258, 100)],
        [(258, 125), (275, 105), (305, 98), (335, 115), (343, 142), (330, 152), (318, 138), (300, 118), (280, 115)],
        [(235, 165), (248, 145), (275, 135), (305, 145), (325, 175), (323, 198), (310, 180), (290, 163), (265, 165), (250, 182), (238, 180)],
        [(250, 215), (262, 202), (278, 208), (284, 225), (275, 222), (265, 212)],
    ):
        for k in range(4):
            p.shape(turned(smooth(at(petal)), 90 * k))
    return p


def wedges():
    p = Plate()
    for k in range(8):
        p.shape(turned(at([(140, 104), (186, 57), (249, 66), (233, 195)]), 45 * k))
    return p


def two_blocks():
    p = Plate()
    p.draw.rounded_rectangle([px(-.17), px(-.79), px(.17), px(-.19)], radius=.07 * N / 2, fill=LIGHT)
    p.img = p.img.rotate(-19, resample=Image.BICUBIC)
    return twice(p)


def holes():
    p = Plate()
    for x, y, r in (
        (100, 166, 65), (411, 308, 65), (198, 412, 65), (244, 110, 42), (361, 89, 41), (298, 226, 41), (70, 322, 40),
        (334, 425, 44), (208, 198, 18), (458, 200, 19), (376, 186, 15), (427, 147, 10), (143, 272, 14), (290, 336, 15),
        (208, 292, 11), (89, 406, 10), (205, 25, 12), (284, 26, 12), (27, 246, 12), (135, 60, 9),
    ):
        p.disc((x - 250) / 250, (y - 250) / 250, r / 250)
    return p


def squares():
    p = Plate()
    for outer, inner in ((.84, .77), (.62, .48), (.34, .16)):
        for r, fill in ((outer, LIGHT), (inner, BLACK)):
            p.shape(turned([(0, -r), (r, 0), (0, r), (-r, 0)], 3), fill)
    for k in (0, 90):
        p.shape(turned([(-.02, -1), (.02, -1), (.02, 1), (-.02, 1)], 3 + k), BLACK)
    return p


def ring():
    p = Plate()
    p.disc(0, 0, .77)
    p.disc(0, 0, .655, BLACK)
    return p


if __name__ == "__main__":
    for wheel, gobos in (
        (1, (stars, dashes, half_rays, hooks, blades, diamond, bar)),
        (2, (zigzags, pinwheels, swirl, wedges, two_blocks, holes, squares, ring)),
    ):
        for i, make in enumerate(gobos, 1):
            make().save(f"gobo{wheel}_{i}")

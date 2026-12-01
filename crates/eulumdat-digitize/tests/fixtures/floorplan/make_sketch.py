#!/usr/bin/env python3
"""A cellar sketch that is not to scale (our own data): the plan-picture
fixture for dimensions, hatching and stretched scales.

Drawn as people draw with an office program: thin double-line walls, a
hatched part that is not dug out, a dimension chain under the building
(two rooms and the overall length), a vertical dimension on the right
written bottom to top, a door between the rooms, a window, a level under
a room's name. The picture is 90 px per metre across but 125 px per metre
down, so only the written dimensions give the right sizes.

  sketch_not_to_scale.png    the picture
  sketch_texts.json          its texts with their boxes (as text
                             recognition gives them) and the rooms expected

    python3 make_sketch.py            (needs Pillow and an Arial / Helvetica
                                       font; macOS or Linux)
"""
import json
import os

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
SX, SY = 90.0, 125.0  # px per metre across / down
MX, MY = 60, 110  # margins (px)
INK = (20, 20, 20)
HATCH = (150, 150, 150)


def px(x, y):
    return (MX + x * SX, MY + y * SY)


def font(size):
    for f in (
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/System/Library/Fonts/Helvetica.ttc",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ):
        if os.path.exists(f):
            return ImageFont.truetype(f, size)
    raise SystemExit("no TrueType font found")


# building (m): outer wall 0.30, inner wall 0.24
X = [0.0, 0.30, 2.90, 3.14, 6.64, 6.88, 9.68, 9.98]  # faces along x
Y = [0.0, 0.30, 3.90, 4.20]  # faces along y
W_IMG = int(px(X[-1], 0)[0] + 140)
H_IMG = int(px(0, Y[-1])[1] + 190)

img = Image.new("RGB", (W_IMG, H_IMG), "white")
dr = ImageDraw.Draw(img)
texts = []


def line(a, b, w=2, fill=INK):
    dr.line([px(*a), px(*b)], fill=fill, width=w)


def text(t, centre_px, size=17, turn=0, underline=False):
    f = font(size)
    l, top, r, bottom = f.getbbox(t)
    tw, th = r - l, bottom - top
    tile = Image.new("RGB", (tw + 8, th + 8), "white")
    ImageDraw.Draw(tile).text((4 - l, 4 - top), t, font=f, fill=INK)
    if underline:
        ImageDraw.Draw(tile).line([(4, th + 6), (tw + 4, th + 6)], fill=INK, width=2)
    if turn == 90:
        tile = tile.rotate(90, expand=True)
    x0 = int(centre_px[0] - tile.width / 2)
    y0 = int(centre_px[1] - tile.height / 2)
    img.paste(tile, (x0, y0))
    # the box text recognition gives: the glyphs with a margin of a third
    # of their height
    m = th // 3
    if turn == 90:
        box = [x0 + 4 - m, y0 + 4 - m, x0 + 4 + th + m, y0 + 4 + tw + m]
    else:
        box = [x0 + 4 - m, y0 + 4 - m, x0 + 4 + tw + m, y0 + 4 + th + m]
    texts.append({"text": t, "box": box, "turn": turn})


# outer faces and inner faces of the outer walls
for (a, b) in [((X[0], Y[0]), (X[-1], Y[0])), ((X[0], Y[-1]), (X[-1], Y[-1])),
               ((X[0], Y[0]), (X[0], Y[-1])), ((X[-1], Y[0]), (X[-1], Y[-1]))]:
    line(a, b)
# the hatched part (not dug out): its box and grey diagonal lines
hx0, hx1, hy0, hy1 = X[1], X[2], Y[1], Y[2]
for (a, b) in [((hx0, hy0), (hx1, hy0)), ((hx0, hy1), (hx1, hy1)),
               ((hx0, hy0), (hx0, hy1)), ((hx1, hy0), (hx1, hy1))]:
    line(a, b)
x0p, y0p = px(hx0, hy0)
x1p, y1p = px(hx1, hy1)
step = 14
k = -int(y1p - y0p)
while k < x1p - x0p:
    # a line x - y = k inside the box
    pts = []
    for (xa, ya) in [(x0p + k + (y - y0p), y) for y in (y0p, y1p)]:
        pts.append((xa, ya))
    (ax, ay), (bx, by) = pts
    # clip to the box
    if ax < x0p:
        ay += x0p - ax
        ax = x0p
    if bx > x1p:
        by -= bx - x1p
        bx = x1p
    if ax < bx:
        dr.line([(ax + 3, ay + 3), (bx - 3, by - 3)], fill=HATCH, width=3)
    k += step

# the two rooms: inner faces; the wall between them with a door 0.90 m
door = (1.80, 2.70)  # y of the door in the inner wall
for xi in (X[3], X[6]):
    line((xi, Y[1]), (xi, Y[2]))
for xi in (X[4], X[5]):
    line((xi, Y[1]), (xi, door[0]))
    line((xi, door[1]), (xi, Y[2]))
line((X[4], door[0]), (X[5], door[0]))
line((X[4], door[1]), (X[5], door[1]))
for yi in (Y[1], Y[2]):
    line((X[3], yi), (X[6], yi))
# the wall between the hatched part and the first room
line((X[2], Y[1]), (X[3], Y[1]))
line((X[2], Y[2]), (X[3], Y[2]))
# a window 1.00 m in the south wall of the first room
wx = (4.40, 5.40)
dr.rectangle([px(wx[0], Y[2]), px(wx[1], Y[3])], fill="white")
line((wx[0], Y[2]), (wx[0], Y[3]))
line((wx[1], Y[2]), (wx[1], Y[3]))
line((wx[0], (Y[2] + Y[3]) / 2), (wx[1], (Y[2] + Y[3]) / 2), w=1)

# names and a level
text("Hobby", px((X[3] + X[4]) / 2, 1.9), 20)
text("Vorrat", px((X[5] + X[6]) / 2, 1.9), 20)
text("-1,80", px((X[5] + X[6]) / 2, 2.45), 15, underline=True)
text("Kellergeschoss", (W_IMG / 2, 45), 30)

# dimension chain under the building: extension lines from the building
# down past both lines, a chain line (the two rooms) and the overall line


def arrow(xp, yp, d):
    # a small filled arrowhead pointing along d (+1 right, -1 left)
    dr.polygon([(xp, yp), (xp - 9 * d, yp - 4), (xp - 9 * d, yp + 4)], fill=INK)


chain_y = px(0, Y[-1])[1] + 50
total_y = chain_y + 55
for xi in (X[0], X[-1]):
    xp = px(xi, 0)[0]
    dr.line([(xp, px(0, Y[-1])[1]), (xp, total_y + 12)], fill=INK, width=1)
for xi in (X[3], X[4], X[5], X[6]):
    xp = px(xi, 0)[0]
    dr.line([(xp, chain_y - 14), (xp, chain_y + 14)], fill=INK, width=1)
for (a, b, label) in [(X[3], X[4], "3,50"), (X[5], X[6], "2,80")]:
    xa, xb = px(a, 0)[0], px(b, 0)[0]
    dr.line([(xa, chain_y), (xb, chain_y)], fill=INK, width=1)
    arrow(xa, chain_y, -1)
    arrow(xb, chain_y, 1)
    text(label, ((xa + xb) / 2, chain_y - 14), 15)
xa, xb = px(X[0], 0)[0], px(X[-1], 0)[0]
dr.line([(xa, total_y), (xb, total_y)], fill=INK, width=1)
arrow(xa, total_y, -1)
arrow(xb, total_y, 1)
text("9,98", ((xa + xb) / 2, total_y - 14), 15)

# vertical dimension on the right: the rooms' depth, written bottom to top
vx = px(X[-1], 0)[0] + 60
ya, yb = px(0, Y[1])[1], px(0, Y[2])[1]
for yp in (ya, yb):
    dr.line([(vx - 14, yp), (vx + 14, yp)], fill=INK, width=1)
    dr.line([(px(X[-1], 0)[0] + 6, yp), (vx + 14, yp)], fill=INK, width=1)
dr.line([(vx, ya), (vx, yb)], fill=INK, width=1)
dr.polygon([(vx, ya), (vx - 4, ya + 9), (vx + 4, ya + 9)], fill=INK)
dr.polygon([(vx, yb), (vx - 4, yb - 9), (vx + 4, yb - 9)], fill=INK)
text("3,60", (vx - 14, (ya + yb) / 2), 15, turn=90)

img.save(os.path.join(HERE, "sketch_not_to_scale.png"), optimize=True)
with open(os.path.join(HERE, "sketch_texts.json"), "w") as f:
    json.dump(
        {
            "px_per_m": [SX, SY],
            "texts": texts,
            "rooms": [
                {"name": "Hobby", "area": round((X[4] - X[3]) * (Y[2] - Y[1]), 4)},
                {"name": "Vorrat", "area": round((X[6] - X[5]) * (Y[2] - Y[1]), 4)},
            ],
        },
        f,
        indent=1,
        ensure_ascii=False,
    )
print("sketch_not_to_scale.png", img.size, len(texts), "texts")

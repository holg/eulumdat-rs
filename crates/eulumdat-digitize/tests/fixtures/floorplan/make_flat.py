#!/usr/bin/env python3
"""A flat's bathroom, WC and kitchen with their fixtures (our own data):
the fixture for "fixtures belong to the room".

Double-line walls (24 cm outer, 11.5 cm inner); in the bathroom ("Bad/WC")
a bathtub and a shower tray along the north wall, a toilet and a
washbasin; in the WC a toilet and a washbasin; in the kitchen ("Küche") a
worktop 60 cm deep along the north and west walls with a hob (four
rings), a fridge, and a sink with its draining board. Every fixture is
drawn with thin lines against a wall, as plans draw them. Written as:

  flat.svg           an A4 sheet at 1:50 (width in mm, "M 1:50")
  flat_100dpi.png    the same as a picture
  flat_rooms.json    rooms (name, area wall to wall) and fixtures (kind,
                     centre in m from the building's north-west corner)

    python3 make_flat.py              (needs Pillow for the picture)
"""
import json
import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
OUT, IN = 0.24, 0.115
# inner faces (m, y south): x of the west face, the east faces; y faces
X0 = OUT                    # west inner face of every room
BATH = (X0, OUT, X0 + 3.60, OUT + 2.20)           # Bad/WC
WC = (X0, BATH[3] + IN, X0 + 3.60, BATH[3] + IN + 1.20)
KITCHEN = (X0, WC[3] + IN, X0 + 3.60, WC[3] + IN + 3.00)
ROOMS = [("Bad/WC", BATH), ("WC", WC), ("Küche", KITCHEN)]
W_TOTAL = KITCHEN[2] + OUT
H_TOTAL = KITCHEN[3] + OUT

lines = []       # (x0, y0, x1, y1, width_mm) in metres
paths = []       # svg path data in metres (thin)
circles = []     # (cx, cy, r)
texts = []       # (text, x, y, size_m)
fixtures = []    # (kind, cx, cy)


def wall_box(x0, y0, x1, y1, t):
    """A room's inner face and the wall's outer face t metres out."""
    for (a, b, c, d) in [(x0, y0, x1, y0), (x1, y0, x1, y1), (x1, y1, x0, y1), (x0, y1, x0, y0)]:
        lines.append((a, b, c, d, 0.5))


def rect(x0, y0, x1, y1, rx=0.0):
    paths.append(("rect", x0, y0, x1, y1, rx))


# walls: the outer outline and each room's inner faces (a door gap cut
# into the inner faces by a bridge-able opening is left out: rooms closed)
lines += [(0, 0, W_TOTAL, 0, 0.5), (W_TOTAL, 0, W_TOTAL, H_TOTAL, 0.5),
          (W_TOTAL, H_TOTAL, 0, H_TOTAL, 0.5), (0, H_TOTAL, 0, 0, 0.5)]
for _, r in ROOMS:
    wall_box(*r, IN)

# Bad/WC: bathtub (1.70 × 0.75) and shower (0.90 × 0.90) on the north wall
bx0, by0, bx1, by1 = BATH
rect(bx0, by0, bx0 + 1.70, by0 + 0.75)
rect(bx0 + 0.08, by0 + 0.08, bx0 + 1.62, by0 + 0.67, 0.25)
circles.append((bx0 + 1.45, by0 + 0.375, 0.04))
fixtures.append(("bathtub", bx0 + 0.85, by0 + 0.375))
rect(bx0 + 1.75, by0, bx0 + 2.65, by0 + 0.90)
rect(bx0 + 1.81, by0 + 0.06, bx0 + 2.59, by0 + 0.84, 0.06)
circles.append((bx0 + 2.45, by0 + 0.70, 0.035))
paths.append(("line", bx0 + 1.85, by0 + 0.10, bx0 + 2.42, by0 + 0.67))
fixtures.append(("shower", bx0 + 2.20, by0 + 0.45))


def toilet(x, y_wall, down=True):
    """Tank against the wall at y_wall, bowl in front (down = south)."""
    s = 1 if down else -1
    rect(x - 0.20, min(y_wall, y_wall + s * 0.18), x + 0.20, max(y_wall, y_wall + s * 0.18))
    cy = y_wall + s * 0.42
    paths.append(("ellipse", x, cy, 0.18, 0.24))
    fixtures.append(("toilet", x, y_wall + s * 0.33))


def basin(x, y_wall, down=True):
    s = 1 if down else -1
    y0, y1 = sorted((y_wall, y_wall + s * 0.45))
    rect(x - 0.30, y0, x + 0.30, y1, 0.08)
    yi0, yi1 = sorted((y_wall + s * 0.06, y_wall + s * 0.38))
    rect(x - 0.22, yi0, x + 0.22, yi1, 0.06)
    circles.append((x, (yi0 + yi1) / 2, 0.025))
    fixtures.append(("washbasin", x, (y0 + y1) / 2))


toilet(bx0 + 0.45, by1, down=False)
basin(bx0 + 1.80, by1, down=False)
wx0, wy0, wx1, wy1 = WC
toilet(wx0 + 0.45, wy0)
basin(wx0 + 1.50, wy0)

# Küche: worktop 0.60 deep on the north wall (hob, fridge) and the west
# wall (sink with draining board)
kx0, ky0, kx1, ky1 = KITCHEN
D = 0.60
paths.append(("poly", [(kx0, ky0), (kx0 + 3.00, ky0), (kx0 + 3.00, ky0 + D), (kx0 + D, ky0 + D),
                       (kx0 + D, ky0 + 2.30), (kx0, ky0 + 2.30)]))
rect(kx0 + 0.90, ky0, kx0 + 1.50, ky0 + D)
for (dx, dy, r) in [(0.15, 0.15, 0.09), (0.45, 0.15, 0.07), (0.15, 0.45, 0.07), (0.45, 0.45, 0.09)]:
    circles.append((kx0 + 0.90 + dx, ky0 + dy, r))
fixtures.append(("hob", kx0 + 1.20, ky0 + 0.30))
rect(kx0 + 2.40, ky0, kx0 + 3.00, ky0 + D)
# the fridge's freezer stars


def star(cx, cy, r):
    pts = []
    for k in range(10):
        a = -math.pi / 2 + k * math.pi / 5
        rr = r if k % 2 == 0 else r * 0.45
        pts.append((cx + rr * math.cos(a), cy + rr * math.sin(a)))
    paths.append(("poly", pts))


for (dx, dy) in [(0.30, 0.18), (0.18, 0.40), (0.42, 0.40)]:
    star(kx0 + 2.40 + dx, ky0 + dy, 0.08)
fixtures.append(("appliance", kx0 + 2.70, ky0 + 0.30))
fixtures.append(("worktop", kx0 + 1.50, ky0 + 0.30))
# sink: basin and a draining board of ribs on the west wall
rect(kx0 + 0.04, ky0 + 0.80, kx0 + 0.56, ky0 + 1.30, 0.05)
circles.append((kx0 + 0.42, ky0 + 1.18, 0.025))
rect(kx0 + 0.04, ky0 + 1.34, kx0 + 0.56, ky0 + 1.86)
for k in range(1, 9):
    yy = ky0 + 1.34 + k * 0.52 / 9
    paths.append(("line", kx0 + 0.08, yy, kx0 + 0.52, yy))
fixtures.append(("sink", kx0 + 0.30, ky0 + 1.33))

for name, (x0, y0, x1, y1) in ROOMS:
    texts.append((name, (x0 + x1) / 2 + 0.3, (y0 + y1) / 2 + 0.3, 0.18))
texts.append(("M 1:50", W_TOTAL - 1.0, H_TOTAL + 0.9, 0.2))

# ------------------------------------------------------------------ SVG
S = 20.0  # mm per metre at 1:50
OX, OY = 20.0, 20.0
PAGE = (210.0, 297.0)


def mm(x, y):
    return OX + x * S, OY + y * S


def svg():
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{PAGE[0]:.0f}mm" height="{PAGE[1]:.0f}mm" viewBox="0 0 {PAGE[0]:.0f} {PAGE[1]:.0f}">',
           '<style>.w{stroke:#222;stroke-width:0.5;fill:none}.f{stroke:#555;stroke-width:0.18;fill:none}.t{font-family:Arial;font-size:3.6px}</style>',
           '<rect width="100%" height="100%" fill="white"/>']
    for (a, b, c, d, w) in lines:
        (x0, y0), (x1, y1) = mm(a, b), mm(c, d)
        out.append(f'<line class="w" x1="{x0:.3f}" y1="{y0:.3f}" x2="{x1:.3f}" y2="{y1:.3f}"/>')
    for p in paths:
        if p[0] == "rect":
            _, a, b, c, d, rx = p
            (x0, y0), (x1, y1) = mm(a, b), mm(c, d)
            out.append(f'<rect class="f" x="{x0:.3f}" y="{y0:.3f}" width="{x1 - x0:.3f}" height="{y1 - y0:.3f}" rx="{rx * S:.3f}"/>')
        elif p[0] == "line":
            _, a, b, c, d = p
            (x0, y0), (x1, y1) = mm(a, b), mm(c, d)
            out.append(f'<line class="f" x1="{x0:.3f}" y1="{y0:.3f}" x2="{x1:.3f}" y2="{y1:.3f}"/>')
        elif p[0] == "ellipse":
            _, cx, cy, rx, ry = p
            (x, y) = mm(cx, cy)
            out.append(f'<ellipse class="f" cx="{x:.3f}" cy="{y:.3f}" rx="{rx * S:.3f}" ry="{ry * S:.3f}"/>')
        elif p[0] == "poly":
            pts = " ".join(f"{mm(x, y)[0]:.3f},{mm(x, y)[1]:.3f}" for x, y in p[1])
            out.append(f'<polygon class="f" points="{pts}"/>')
    for (cx, cy, r) in circles:
        x, y = mm(cx, cy)
        out.append(f'<circle class="f" cx="{x:.3f}" cy="{y:.3f}" r="{r * S:.3f}"/>')
    for (t, x, y, s) in texts:
        px, py = mm(x, y)
        out.append(f'<text class="t" x="{px:.3f}" y="{py:.3f}">{t}</text>')
    out.append("</svg>")
    return "\n".join(out)


def picture(dpi):
    from PIL import Image, ImageDraw, ImageFont
    k = dpi / 25.4
    img = Image.new("RGB", (round(PAGE[0] * k), round(PAGE[1] * k)), "white")
    dr = ImageDraw.Draw(img)
    P = lambda x, y: (mm(x, y)[0] * k, mm(x, y)[1] * k)
    for (a, b, c, d, w) in lines:
        dr.line([P(a, b), P(c, d)], fill=(30, 30, 30), width=2)
    for p in paths:
        if p[0] == "rect":
            _, a, b, c, d, rx = p
            dr.rounded_rectangle([P(a, b), P(c, d)], radius=rx * S * k, outline=(80, 80, 80), width=1)
        elif p[0] == "line":
            _, a, b, c, d = p
            dr.line([P(a, b), P(c, d)], fill=(80, 80, 80), width=1)
        elif p[0] == "ellipse":
            _, cx, cy, rx, ry = p
            dr.ellipse([P(cx - rx, cy - ry), P(cx + rx, cy + ry)], outline=(80, 80, 80), width=1)
        elif p[0] == "poly":
            dr.polygon([P(x, y) for x, y in p[1]], outline=(80, 80, 80))
    for (cx, cy, r) in circles:
        dr.ellipse([P(cx - r, cy - r), P(cx + r, cy + r)], outline=(80, 80, 80), width=1)
    font = None
    for f in ("/System/Library/Fonts/Supplemental/Arial.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"):
        if os.path.exists(f):
            font = ImageFont.truetype(f, int(3.6 * k))
    for (t, x, y, s) in texts:
        dr.text((P(x, y)[0], P(x, y)[1] - 3.6 * k), t, fill=(20, 20, 20), font=font)
    return img


open(os.path.join(HERE, "flat.svg"), "w").write(svg())
picture(100).save(os.path.join(HERE, "flat_100dpi.png"), optimize=True)
json.dump({
    "rooms": [{"name": n, "area": round((r[2] - r[0]) * (r[3] - r[1]), 4)} for n, r in ROOMS],
    "fixtures": [{"kind": k, "x": round(x, 3), "y": round(y, 3)} for k, x, y in fixtures],
}, open(os.path.join(HERE, "flat_rooms.json"), "w"), indent=1, ensure_ascii=False)
print("flat.svg, flat_100dpi.png:", len(fixtures), "fixtures")

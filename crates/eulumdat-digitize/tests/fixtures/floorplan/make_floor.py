#!/usr/bin/env python3
"""Synthetic office floor (our own data) as the floor-plan import fixtures.

One floor, 32 × 14 m, drawn as an architect would: double-line walls
(outer 30 cm, corridor 20 cm, partitions 12 cm) with grey poché, door
openings with leaf + swing arc, windows cut into the outer wall, desks,
a dimension chain, room stamps (name, number, area) and a title block
with the scale. Written as:

  floor_mm.dxf        DXF R2000, $INSUNITS 4 (mm), y up, blocks for doors,
                      desks and stamps (attributes), solid hatch poché
  floor_rot17.dxf     the same in metres ($INSUNITS 6), turned by 17°
  floor_1-100.pdf     A3 landscape, vector, scale 1:100, title block "M 1:100"
  floor.svg           the A3 sheet as SVG (viewBox in mm, width="420mm")
  floor_100dpi.png    the A3 sheet as a picture, 100 dpi
  floor_scan.pdf      that picture alone in a PDF (a scanned plan)
  floor_rooms.json    the oracle: each room's name, polygon (m, x east, y
                      south from the building's north-west corner) and area

    python3 make_floor.py            (needs Pillow for the picture)
"""
import io
import json
import math
import os
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
W, D = 32.0, 14.0  # building, metres

# ---------------------------------------------------------------- geometry
# walls as rectangles (x0, y0, x1, y1) in metres, y south; openings cut out


def wall_h(yc, t, x0, x1, gaps):
    out, x = [], x0
    for a, b in sorted(gaps):
        if a > x:
            out.append((x, yc - t / 2, a, yc + t / 2))
        x = b
    if x < x1:
        out.append((x, yc - t / 2, x1, yc + t / 2))
    return out


def wall_v(xc, t, y0, y1, gaps):
    return [(a, b, c, d) for (b, a, d, c) in wall_h(xc, t, y0, y1, gaps)]


north_x = [0.3, 4.44, 4.56, 8.94, 9.06, 13.44, 13.56, 20.94, 21.06, 25.44, 25.56, 31.7]
north = [("Büro", "1.01"), ("Büro", "1.02"), ("Büro", "1.03"), ("Besprechung", "1.04"), ("Büro", "1.05"), ("Büro", "1.06")]
south = [("Büro", "1.07", 0.3, 5.94), ("WC", "1.08", 6.06, 8.94), ("Lager", "1.09", 9.06, 11.94)]

# doors in the corridor walls: (x0, x1, side) side = "n" (room north of the
# corridor: leaf swings north) or "s"
doors = []
for k in range(6):
    x0, x1 = north_x[2 * k], north_x[2 * k + 1]
    doors.append((x1 - 1.25, x1 - 0.35, "n") if k != 3 else (14.0, 15.0, "n"))
doors += [(4.6, 5.5, "s"), (7.5, 8.3, "s"), (10.4, 11.3, "s"), (16.0, 17.0, "s"), (24.0, 25.0, "s"), (28.6, 29.5, "s")]

# windows in the outer walls: centred in the rooms, 1.5 m (1.2 in the WC)
win_n = [((north_x[2 * k] + north_x[2 * k + 1]) / 2 - 0.75, (north_x[2 * k] + north_x[2 * k + 1]) / 2 + 0.75) for k in range(6)]
win_s = [(2.3, 3.8), (6.9, 8.1), (14.0, 15.5), (18.0, 19.5), (22.0, 23.5)]

walls = []
walls += wall_h(0.15, 0.3, 0.0, W, win_n)          # north facade
walls += wall_h(13.85, 0.3, 0.0, W, win_s)         # south facade
walls += wall_v(0.15, 0.3, 0.3, 13.7, [])          # west
walls += wall_v(31.85, 0.3, 0.3, 13.7, [])         # east
walls += wall_h(5.5, 0.2, 0.3, 31.7, [(a, b) for a, b, s in doors if s == "n"])
walls += wall_h(7.5, 0.2, 0.3, 31.7, [(a, b) for a, b, s in doors if s == "s"])
for xc in (4.5, 9.0, 13.5, 21.0, 25.5):
    walls += wall_v(xc, 0.12, 0.3, 5.4, [])
for xc in (6.0, 9.0, 12.0):
    walls += wall_v(xc, 0.12, 7.6, 13.7, [])
walls += wall_v(27.4, 0.2, 7.6, 10.6, [])           # stair core
walls += wall_h(10.5, 0.2, 27.5, 31.7, [])

rooms = []
for k, (name, num) in enumerate(north):
    x0, x1 = north_x[2 * k], north_x[2 * k + 1]
    rooms.append((name, num, [(x0, 0.3), (x1, 0.3), (x1, 5.4), (x0, 5.4)]))
rooms.append(("Flur", "1.00", [(0.3, 5.6), (31.7, 5.6), (31.7, 7.4), (0.3, 7.4)]))
for name, num, x0, x1 in south:
    rooms.append((name, num, [(x0, 7.6), (x1, 7.6), (x1, 13.7), (x0, 13.7)]))
rooms.append(("Großraum", "1.10", [(12.06, 7.6), (27.3, 7.6), (27.3, 10.6), (31.7, 10.6), (31.7, 13.7), (12.06, 13.7)]))
rooms.append(("Treppe", "1.11", [(27.5, 7.6), (31.7, 7.6), (31.7, 10.4), (27.5, 10.4)]))


def area(poly):
    return abs(sum(poly[i][0] * poly[(i + 1) % len(poly)][1] - poly[(i + 1) % len(poly)][0] * poly[i][1] for i in range(len(poly)))) / 2


def centre(poly):
    xs, ys = [p[0] for p in poly], [p[1] for p in poly]
    return (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2


# a stamp place: the L-shaped room gets its stamp in the wide part
def stamp_at(name, poly):
    if name == "Großraum":
        return 19.0, 11.0
    return centre(poly)


def german(v):
    return f"{v:.2f}".replace(".", ",")


# desks (x, y, w, h) inside the offices, away from the walls
desks = []
for k, (name, _) in enumerate(north):
    x0, x1 = north_x[2 * k], north_x[2 * k + 1]
    if name == "Besprechung":
        desks.append((15.2, 2.0, 4.0, 1.2))
    else:
        desks.append((x0 + 0.8, 1.2, 1.6, 0.8))
desks += [(1.2, 10.5, 1.6, 0.8), (14.0, 11.6, 1.6, 0.8), (17.0, 11.6, 1.6, 0.8), (20.0, 11.6, 1.6, 0.8)]

stairs = [(27.5, 31.7, 7.9 + 0.28 * k) for k in range(9)]  # step lines

# ------------------------------------------------------------------- DXF


class Dxf:
    def __init__(self):
        self.out = []

    def p(self, code, value):
        self.out.append(f"{code}\n{value}\n")

    def text(self):
        return "".join(self.out)


def dxf_file(path, unit_code, to_dxf, scale_note):
    """to_dxf: (x, y) metres y south → DXF coordinates (y up)."""
    d = Dxf()
    p = d.p
    u = 1000.0 if unit_code == 4 else 1.0
    p(0, "SECTION"); p(2, "HEADER")
    p(9, "$ACADVER"); p(1, "AC1015")
    p(9, "$INSUNITS"); p(70, unit_code)
    p(0, "ENDSEC")
    p(0, "SECTION"); p(2, "TABLES"); p(0, "TABLE"); p(2, "LAYER")
    for name in ("A-WALL", "A-WALL-PATT", "A-DOOR", "A-GLAZ", "A-FURN", "A-STAIR", "A-DIMS", "A-AREA-IDEN", "A-ANNO"):
        p(0, "LAYER"); p(2, name); p(70, 0); p(62, 7)
    p(0, "ENDTAB"); p(0, "ENDSEC")
    # blocks: a door 1 unit wide (hinge at 0,0; leaf up), a desk, a stamp
    p(0, "SECTION"); p(2, "BLOCKS")
    p(0, "BLOCK"); p(8, "0"); p(2, "DOOR"); p(70, 0); p(10, 0); p(20, 0)
    p(0, "LINE"); p(8, "0"); p(10, 0); p(20, 0); p(11, 0); p(21, 1)
    p(0, "ARC"); p(8, "0"); p(10, 0); p(20, 0); p(40, 1); p(50, 0); p(51, 90)
    p(0, "ENDBLK"); p(8, "0")
    p(0, "BLOCK"); p(8, "0"); p(2, "DESK"); p(70, 0); p(10, 0); p(20, 0)
    p(0, "LWPOLYLINE"); p(8, "0"); p(90, 4); p(70, 1)
    for x, y in ((0, 0), (1, 0), (1, 1), (0, 1)):
        p(10, x); p(20, y)
    p(0, "ENDBLK"); p(8, "0")
    p(0, "BLOCK"); p(8, "0"); p(2, "STAMP"); p(70, 2); p(10, 0); p(20, 0)
    for tag in ("NAME", "NUMBER", "AREA"):
        p(0, "ATTDEF"); p(8, "0"); p(10, 0); p(20, 0); p(40, 1); p(1, ""); p(3, tag); p(2, tag); p(70, 0)
    p(0, "ENDBLK"); p(8, "0")
    p(0, "ENDSEC")

    p(0, "SECTION"); p(2, "ENTITIES")

    def poly(layer, pts, closed=True):
        p(0, "LWPOLYLINE"); p(8, layer); p(90, len(pts)); p(70, 1 if closed else 0)
        for x, y in pts:
            X, Y = to_dxf(x, y)
            p(10, f"{X * u:.4f}"); p(20, f"{Y * u:.4f}")

    def line(layer, a, b):
        (X0, Y0), (X1, Y1) = to_dxf(*a), to_dxf(*b)
        p(0, "LINE"); p(8, layer); p(10, f"{X0 * u:.4f}"); p(20, f"{Y0 * u:.4f}"); p(11, f"{X1 * u:.4f}"); p(21, f"{Y1 * u:.4f}")

    def rect_pts(r):
        x0, y0, x1, y1 = r
        return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]

    # the direction of the DXF x axis turned from the building's x axis
    (ax, ay), (bx, by) = to_dxf(0, 0), to_dxf(1, 0)
    turn = math.degrees(math.atan2(by - ay, bx - ax))

    for r in walls:
        poly("A-WALL", rect_pts(r))
        # solid poché as a hatch with a polyline boundary
        p(0, "HATCH"); p(8, "A-WALL-PATT"); p(2, "SOLID"); p(70, 1); p(71, 0); p(91, 1)
        p(92, 2); p(72, 0); p(73, 1); p(93, 4)
        for x, y in rect_pts(r):
            X, Y = to_dxf(x, y)
            p(10, f"{X * u:.4f}"); p(20, f"{Y * u:.4f}")
        p(97, 0); p(75, 0); p(76, 1); p(98, 0)
    for a, b in win_n:
        for y in (0.0, 0.15, 0.3):
            line("A-GLAZ", (a, y), (b, y))
    for a, b in win_s:
        for y in (13.7, 13.85, 14.0):
            line("A-GLAZ", (a, y), (b, y))
    for a, b, side in doors:
        # hinge at the west jamb on the room's face; leaf into the room
        if side == "n":
            hinge, yscale = (a, 5.4), 1
        else:
            hinge, yscale = (a, 7.6), -1
        X, Y = to_dxf(*hinge)
        w = (b - a) * u
        p(0, "INSERT"); p(8, "A-DOOR"); p(2, "DOOR"); p(10, f"{X * u:.4f}"); p(20, f"{Y * u:.4f}")
        p(41, f"{w:.4f}"); p(42, f"{w * yscale:.4f}"); p(50, f"{turn:.6f}")
    for x, y, w, h in desks:
        X, Y = to_dxf(x, y + h)  # block origin = lower-left in DXF (y up)
        p(0, "INSERT"); p(8, "A-FURN"); p(2, "DESK"); p(10, f"{X * u:.4f}"); p(20, f"{Y * u:.4f}")
        p(41, f"{w * u:.4f}"); p(42, f"{h * u:.4f}"); p(50, f"{turn:.6f}")
    for x0, x1, y in stairs:
        line("A-STAIR", (x0, y), (x1, y))
    # dimension chain north of the building
    line("A-DIMS", (0, -1.0), (W, -1.0))
    for x in (0, 4.5, 9.0, 13.5, 21.0, 25.5, W):
        line("A-DIMS", (x, -1.2), (x, -0.8))
    X, Y = to_dxf(W / 2, -1.3)
    p(0, "TEXT"); p(8, "A-DIMS"); p(10, f"{X * u:.4f}"); p(20, f"{Y * u:.4f}"); p(40, f"{0.25 * u:.4f}"); p(1, "32,00"); p(50, f"{turn:.6f}")
    # room stamps: an insert with attributes
    for name, num, pl in rooms:
        cx, cy = stamp_at(name, pl)
        X, Y = to_dxf(cx, cy)
        p(0, "INSERT"); p(8, "A-AREA-IDEN"); p(66, 1); p(2, "STAMP"); p(10, f"{X * u:.4f}"); p(20, f"{Y * u:.4f}"); p(50, f"{turn:.6f}")
        for k, (tag, value, h) in enumerate((("NAME", name, 0.35), ("NUMBER", num, 0.25), ("AREA", german(area(pl)) + " m²", 0.25))):
            TX, TY = to_dxf(cx - 0.6, cy - 0.3 + 0.45 * k)
            p(0, "ATTRIB"); p(8, "0"); p(10, f"{TX * u:.4f}"); p(20, f"{TY * u:.4f}"); p(40, f"{h * u:.4f}")
            p(1, value); p(2, tag); p(70, 0); p(50, f"{turn:.6f}")
        p(0, "SEQEND"); p(8, "A-AREA-IDEN")
    X, Y = to_dxf(24.0, 16.0)
    p(0, "TEXT"); p(8, "A-ANNO"); p(10, f"{X * u:.4f}"); p(20, f"{Y * u:.4f}"); p(40, f"{0.4 * u:.4f}"); p(1, "Grundriss 1. Obergeschoss"); p(50, f"{turn:.6f}")
    if scale_note:
        X, Y = to_dxf(24.0, 16.7)
        p(0, "TEXT"); p(8, "A-ANNO"); p(10, f"{X * u:.4f}"); p(20, f"{Y * u:.4f}"); p(40, f"{0.3 * u:.4f}"); p(1, scale_note); p(50, f"{turn:.6f}")
    # a dimension entity (skipped by the reader)
    p(0, "DIMENSION"); p(8, "A-DIMS"); p(2, "*D1"); p(70, 0)
    p(0, "ENDSEC"); p(0, "EOF")
    open(path, "w", encoding="utf-8", newline="\r\n").write(d.text())


# ---------------------------------------------------- paper (PDF, SVG, PNG)
PAPER = (420.0, 297.0)    # A3 landscape, mm
OFF = (50.0, 60.0)        # the building's north-west corner on the paper, mm
S = 10.0                  # 1:100 → mm on paper per metre


def paper(x, y):
    return OFF[0] + x * S, OFF[1] + y * S


TITLE = [("Grundriss 1. Obergeschoss", 300, 250, 5.0), ("M 1:100", 300, 262, 4.0)]


def sheet_items():
    """What is on the paper: (kind, data, width mm)."""
    items = []
    for r in walls:
        x0, y0 = paper(r[0], r[1])
        x1, y1 = paper(r[2], r[3])
        items.append(("wall", [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], 0.35))
    for a, b in win_n:
        for y in (0.0, 0.15, 0.3):
            items.append(("line", [paper(a, y), paper(b, y)], 0.13))
    for a, b in win_s:
        for y in (13.7, 13.85, 14.0):
            items.append(("line", [paper(a, y), paper(b, y)], 0.13))
    for a, b, side in doors:
        y = 5.4 if side == "n" else 7.6
        s = -1 if side == "n" else 1  # into the room: north = up = −y
        w = b - a
        items.append(("line", [paper(a, y), paper(a, y + s * w)], 0.18))
        items.append(("arc", (a, y, w, s), 0.13))
    for x, y, w, h in desks:
        items.append(("line", [paper(x, y), paper(x + w, y), paper(x + w, y + h), paper(x, y + h), paper(x, y)], 0.18))
    for x0, x1, y in stairs:
        items.append(("line", [paper(x0, y), paper(x1, y)], 0.13))
    items.append(("line", [paper(0, -1.0), paper(W, -1.0)], 0.13))
    for x in (0, 4.5, 9.0, 13.5, 21.0, 25.5, W):
        items.append(("line", [paper(x, -1.2), paper(x, -0.8)], 0.13))
    # title block frame
    items.append(("line", [(290, 240), (410, 240), (410, 270), (290, 270), (290, 240)], 0.35))
    return items


def arc_points(arc):
    cx, cy, r, sgn = arc
    return [paper(cx + r * math.cos(t), cy + sgn * r * math.sin(t)) for t in [j * math.pi / 2 / 12 for j in range(13)]]


def sheet_texts():
    t = [("32,00", *paper(W / 2 - 0.3, -1.3), 2.5)]
    for name, num, pl in rooms:
        cx, cy = stamp_at(name, pl)
        for k, (value, h) in enumerate(((name, 3.5), (num, 2.5), (german(area(pl)) + " m²", 2.5))):
            x, y = paper(cx - 0.6, cy - 0.3 + 0.45 * k)
            t.append((value, x, y, h))
    t += TITLE
    return t


MM = 72 / 25.4


def pdf_bytes(content: bytes, extra_objects=None, resources="/Font << /F1 5 0 R >>"):
    pw, ph = PAPER[0] * MM, PAPER[1] * MM
    objs = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2f} {ph:.2f}] /Contents 4 0 R /Resources << {resources} >> >>".encode(),
        b"<< /Length %d /Filter /FlateDecode >>\nstream\n" % len(zlib.compress(content)) + zlib.compress(content) + b"\nendstream",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ] + (extra_objects or [])
    out = io.BytesIO()
    out.write(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for i, o in enumerate(objs):
        offsets.append(out.tell())
        out.write(f"{i + 1} 0 obj\n".encode() + o + b"\nendobj\n")
    xref = out.tell()
    out.write(f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n".encode())
    for off in offsets:
        out.write(f"{off:010d} 00000 n \n".encode())
    out.write(f"trailer\n<< /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode())
    return out.getvalue()


def pdf_text(s):
    return "(" + s.replace("\\", "\\\\").replace("(", "\\(").replace(")", "\\)") + ")"


def vector_pdf(path):
    ph = PAPER[1] * MM
    c = []
    P = lambda x, y: f"{x * MM:.3f} {ph - y * MM:.3f}"
    for kind, pts, w in sheet_items():
        if kind == "wall":
            # grey poché, outlined: fill + stroke (B)
            c.append(f"0.35 g 0 G {w * MM:.3f} w {P(*pts[0])} m {P(*pts[1])} l {P(*pts[2])} l {P(*pts[3])} l h B")
        elif kind == "arc":
            # the swing (90°) as three Bézier pieces of 30°
            cx, cy, r, sgn = pts
            pt = lambda t: paper(cx + r * math.cos(t), cy + sgn * r * math.sin(t))
            dv = lambda t: (-r * math.sin(t) * S, sgn * r * math.cos(t) * S)
            step = math.pi / 6
            kk = 4 / 3 * math.tan(step / 4)
            seg = [f"0 G {w * MM:.3f} w {P(*pt(0))} m"]
            for j in range(3):
                t0, t1 = j * step, (j + 1) * step
                p0, p3 = pt(t0), pt(t1)
                d0, d1 = dv(t0), dv(t1)
                c1 = (p0[0] + kk * d0[0], p0[1] + kk * d0[1])
                c2 = (p3[0] - kk * d1[0], p3[1] - kk * d1[1])
                seg.append(f"{P(*c1)} {P(*c2)} {P(*p3)} c")
            seg.append("S")
            c.append(" ".join(seg))
        else:
            s = f"0 G {w * MM:.3f} w {P(*pts[0])} m " + " ".join(f"{P(*q)} l" for q in pts[1:]) + " S"
            c.append(s)
    for text, x, y, h in sheet_texts():
        enc = text.replace("²", "\xb2").replace("ü", "\xfc").replace("ß", "\xdf")
        c.append(f"BT /F1 {h * MM:.2f} Tf {P(x, y)} Td {pdf_text(enc)} Tj ET")
    content = "\n".join(c).encode("latin-1")
    open(path, "wb").write(pdf_bytes(content))


def svg_file(path):
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{PAPER[0]:.0f}mm" height="{PAPER[1]:.0f}mm" viewBox="0 0 {PAPER[0]:.0f} {PAPER[1]:.0f}">',
           "<style>.wall { fill: #595959; stroke: #000; stroke-width: 0.35 } .door { fill: none; stroke: #000; stroke-width: 0.18 }"
           " .thin { fill: none; stroke: #000; stroke-width: 0.13 } text { font-family: Arial }</style>"]
    for kind, pts, w in sheet_items():
        pts = arc_points(pts) if kind == "arc" else pts
        d = "M " + " L ".join(f"{x:.3f} {y:.3f}" for x, y in pts)
        if kind == "wall":
            out.append(f'<path class="wall" d="{d} Z"/>')
        elif kind == "arc":
            out.append(f'<path class="door" d="{d}"/>')
        else:
            out.append(f'<polyline class="thin" points="{" ".join(f"{x:.3f},{y:.3f}" for x, y in pts)}"/>')
    for text, x, y, h in sheet_texts():
        out.append(f'<text x="{x:.2f}" y="{y:.2f}" font-size="{h}">{text}</text>')
    out.append("</svg>")
    open(path, "w", encoding="utf-8").write("\n".join(out))


def picture(dpi):
    from PIL import Image, ImageDraw
    k = dpi / 25.4
    img = Image.new("RGB", (round(PAPER[0] * k), round(PAPER[1] * k)), "white")
    dr = ImageDraw.Draw(img)
    for kind, pts, w in sheet_items():
        pts = arc_points(pts) if kind == "arc" else pts
        q = [(x * k, y * k) for x, y in pts]
        if kind == "wall":
            dr.polygon(q, fill=(89, 89, 89), outline=(0, 0, 0))
        else:
            dr.line(q, fill=(0, 0, 0), width=max(1, round(w * k)))
    for text, x, y, h in sheet_texts():
        dr.text((x * k, (y - h) * k), text, fill=(0, 0, 0))
    return img


def scan_pdf(path, img):
    buf = io.BytesIO()
    img.save(buf, "JPEG", quality=85)
    jpg = buf.getvalue()
    pw, ph = PAPER[0] * MM, PAPER[1] * MM
    content = f"q {pw:.2f} 0 0 {ph:.2f} 0 0 cm /Im1 Do Q".encode()
    image = b"<< /Type /XObject /Subtype /Image /Width %d /Height %d /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length %d >>\nstream\n" % (img.width, img.height, len(jpg)) + jpg + b"\nendstream"
    open(path, "wb").write(pdf_bytes(content, [image], resources="/XObject << /Im1 6 0 R >>"))


def main():
    dxf_file(os.path.join(HERE, "floor_mm.dxf"), 4, lambda x, y: (x, D - y), "M 1:100")
    a = math.radians(17)
    dxf_file(os.path.join(HERE, "floor_rot17.dxf"), 6,
             lambda x, y: (x * math.cos(a) - (D - y) * math.sin(a) + 100.0, x * math.sin(a) + (D - y) * math.cos(a) + 50.0), None)
    vector_pdf(os.path.join(HERE, "floor_1-100.pdf"))
    svg_file(os.path.join(HERE, "floor.svg"))
    img = picture(100)
    img.save(os.path.join(HERE, "floor_100dpi.png"), optimize=True)
    scan_pdf(os.path.join(HERE, "floor_scan.pdf"), img)
    oracle = {
        "building_m": [W, D],
        "paper_mm": {"sheet": PAPER, "building_origin": OFF, "mm_per_m": S},
        "rooms": [{"name": f"{n} {num}", "polygon": [list(q) for q in pl], "area": round(area(pl), 4)} for n, num, pl in rooms],
    }
    json.dump(oracle, open(os.path.join(HERE, "floor_rooms.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(len(rooms), "rooms,", len(walls), "wall pieces")


if __name__ == "__main__":
    main()

"""The protocol's gallery on Android, driven with real input (adb).

What the web's `checks/gallery.py` checks in a browser, here on a device or
an emulator: every kind drawn, the editing rules (typed text goes when the
field is left; a decimal comma reads), choices, switches, buttons, a dialog,
tabs, a handle dragged and a tap on a picture, a table sorted and a cell
edited, a value kept over a restart.

    python3 EulumdatAndroid/checks/gallery.py [--apk path] [--shots]
"""

import os
import struct
import sys
import time
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from android import App, Checks  # noqa: E402

REPO = os.path.dirname(os.path.dirname(HERE))
OUT = os.path.join(REPO, "tmp", "checks", "android")


def png_pixels(png):
    """(width, height, rows of RGBA bytes) of an 8-bit RGBA / RGB PNG (screencap's)."""
    assert png[:8] == b"\x89PNG\r\n\x1a\n"
    pos, idat, w = 8, b"", 0
    while pos < len(png):
        length, kind = struct.unpack(">I4s", png[pos:pos + 8])
        data = png[pos + 8:pos + 8 + length]
        if kind == b"IHDR":
            w, h, depth, colour = struct.unpack(">IIBB", data[:10])
            channels = {6: 4, 2: 3}[colour]
            assert depth == 8
        elif kind == b"IDAT":
            idat += data
        pos += 12 + length
    raw = zlib.decompress(idat)
    stride = w * channels
    rows, prev, i = [], bytearray(stride), 0
    for _ in range(h):
        f = raw[i]
        line = bytearray(raw[i + 1:i + 1 + stride])
        i += 1 + stride
        for x in range(stride):
            a = line[x - channels] if x >= channels else 0
            b = prev[x]
            c = prev[x - channels] if x >= channels else 0
            if f == 1:
                line[x] = (line[x] + a) & 255
            elif f == 2:
                line[x] = (line[x] + b) & 255
            elif f == 3:
                line[x] = (line[x] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        rows.append(bytes(line))
        prev = line
    return w, h, channels, rows


def colour_near(shot, x, y, rgb, reach=12, tol=40):
    """Whether a pixel near (x, y) has about that colour."""
    w, h, ch, rows = shot
    for yy in range(max(0, y - reach), min(h, y + reach + 1)):
        row = rows[yy]
        for xx in range(max(0, x - reach), min(w, x + reach + 1)):
            r, g, b = row[xx * ch], row[xx * ch + 1], row[xx * ch + 2]
            if abs(r - rgb[0]) + abs(g - rgb[1]) + abs(b - rgb[2]) < tol:
                return True
    return False


def items(app, node_id):
    """(text, x, y) of the texts inside a node."""
    import xml.etree.ElementTree as ET
    from android import BOUNDS
    app.shell("uiautomator", "dump", "/sdcard/ui.xml")
    root = ET.fromstring(app.adb("exec-out", "cat", "/sdcard/ui.xml", binary=True))
    found = []

    def walk(el, inside):
        here = inside or el.get("resource-id") == node_id
        if here and (el.get("text") or el.get("content-desc")):
            m = BOUNDS.match(el.get("bounds", ""))
            if m:
                x1, y1, x2, y2 = (int(v) for v in m.groups())
                found.append((el.get("text") or el.get("content-desc"), (x1 + x2) // 2, (y1 + y2) // 2, el))
        for c in el:
            walk(c, here)

    walk(root, False)
    return found


def tap_text(app, node_id, text):
    app.node(node_id)
    for t, x, y, _ in items(app, node_id):
        if t.strip() == text:
            app.tap_at(x, y)
            return True
    return False


def edit_field(app, node_id, text):
    """Focus the text field inside a node, replace what it holds, leave with Enter."""
    app.node(node_id)
    edits = [(x, y) for t, x, y, el in items(app, node_id) if el.get("class") == "android.widget.EditText"]
    n = app.node(node_id)
    if edits:
        x, y = edits[0]
    else:
        x, y = n.x2 - 80, n.centre[1]
    app.tap_at(x, y)
    time.sleep(0.4)
    app.key("KEYCODE_MOVE_END")
    for _ in range(30):
        app.key("KEYCODE_DEL")
    app.type(text)
    time.sleep(0.2)
    app.key("KEYCODE_ENTER")
    time.sleep(1.0)
    app.hide_keyboard()


def main():
    shots = "--shots" in sys.argv
    os.makedirs(OUT, exist_ok=True)
    app = App()
    if "--apk" in sys.argv:
        app.install(sys.argv[sys.argv.index("--apk") + 1])
    c = Checks("android gallery")
    app.clear_log()
    app.open("gallery", cold=True, wait=4)

    # --- controls
    c.check("the gallery opens on its controls", app.node("tabs/numbers/length") is not None)
    shots and app.screenshot(f"{OUT}/gallery_controls.png")
    edit_field(app, "tabs/numbers/length", "3,5")
    read = app.text_of("tabs/numbers/numbers_read") or ""
    c.check("a typed decimal comma reads (3,5 → 3.5 m)", "length 3.5 m" in read, read)
    c.check("a segmented choice takes a press", tap_text(app, "tabs/choices/size", "L"))
    time.sleep(0.8)
    read = app.text_of("tabs/choices/choices_read") or ""
    c.check("… and the screen has it", " · l · " in read, read)
    before = [el.get("checked") for t, x, y, el in items(app, "tabs/toggles/switch")]
    app.tap("tabs/toggles/switch")
    time.sleep(0.8)
    after = [el.get("checked") for t, x, y, el in items(app, "tabs/toggles/switch")]
    c.check("a switch toggles", before != after, f"{before} → {after}")
    app.tap("tabs/buttons/plain")
    time.sleep(0.8)
    c.check("a button press reaches the screen", (app.text_of("last") or "").endswith("default"), app.text_of("last"))
    app.tap("tabs/buttons/dialog")
    time.sleep(1.0)
    shots and app.screenshot(f"{OUT}/gallery_dialog.png")
    dialog = app.dump()
    c.check("a dialog opens", any(k.startswith("ask") for k in dialog), list(dialog)[:5])
    oked = False
    # the dialog's buttons are its actions (OK / Cancel)
    for t, x, y, el in items(app, "ask"):
        if t == "OK":
            app.tap_at(x, y)
            oked = True
    if not oked:
        # (the action row may sit outside the node's own bounds)
        app.shell("uiautomator", "dump", "/sdcard/ui.xml")
        xml = app.adb("exec-out", "cat", "/sdcard/ui.xml", binary=True).decode()
        import re
        m = re.search(r'text="OK"[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"', xml)
        if m:
            x1, y1, x2, y2 = map(int, m.groups())
            app.tap_at((x1 + x2) // 2, (y1 + y2) // 2)
            oked = True
    time.sleep(1.0)
    c.check("… and its action reaches the screen", oked and "dialog ok" in (app.text_of("last") or ""), app.text_of("last"))

    # --- graphics: a handle dragged, a tap leaves a mark
    app.scroll_to_top()
    c.check("tabs switch", tap_text(app, "tabs", "Graphics"))
    time.sleep(1.5)
    plan = app.node("tabs/picture/plan")
    c.check("the plan is drawn", plan is not None)
    if plan:
        dens = int(app.shell("wm", "density").strip().split()[-1]) / 160
        box_w = plan.x2 - plan.x1
        box_h = int(box_w / 1.5)
        left, top = plan.x1, plan.y1
        hx, hy = left + int(60 / 120 * box_w), top + int(40 / 80 * box_h)
        shot0 = png_pixels(app.adb("exec-out", "screencap", "-p", binary=True))
        c.check("the luminaire's handle is where the model says", colour_near(shot0, hx, hy, (0x25, 0x63, 0xEB)))
        app.drag(hx, hy, hx + box_w // 5, hy + box_h // 8, 900)
        time.sleep(1.2)
        shot1 = png_pixels(app.adb("exec-out", "screencap", "-p", binary=True))
        c.check("a dragged handle stays where it was put",
                colour_near(shot1, hx + box_w // 5, hy + box_h // 8, (0x25, 0x63, 0xEB))
                and not colour_near(shot1, hx, hy, (0x25, 0x63, 0xEB), reach=4))
        tx, ty = left + int(20 / 120 * box_w), top + int(15 / 80 * box_h)
        app.tap_at(tx, ty)
        time.sleep(1.2)
        shot2 = png_pixels(app.adb("exec-out", "screencap", "-p", binary=True))
        c.check("a tap on the plan leaves a mark", colour_near(shot2, tx, ty, (0xDC, 0x26, 0x26)))
        shots and app.screenshot(f"{OUT}/gallery_graphics.png")

    # --- output: a table sorted, a cell edited
    app.scroll_to_top()
    c.check("the output tab", tap_text(app, "tabs", "Output"))
    time.sleep(1.5)
    shots and app.screenshot(f"{OUT}/gallery_output.png")
    app.node("tabs/table/grids")
    c.check("a column header sorts", tap_text(app, "tabs/table/grids", "Em"))
    time.sleep(1.0)
    read = app.text_of("tabs/table/table_read") or ""
    c.check("… and the screen has it", "sorted by em" in read, read)
    before = app.text_of("tabs/table/edit_read") or ""
    cells = [(x, y) for t, x, y, el in items(app, "tabs/table/edit") if el.get("class") == "android.widget.EditText"]
    if cells:
        app.tap_at(*cells[0])
        time.sleep(0.4)
        app.key("KEYCODE_MOVE_END")
        for _ in range(8):
            app.key("KEYCODE_DEL")
        app.type("800")
        app.key("KEYCODE_ENTER")
        time.sleep(1.2)
        app.hide_keyboard()
    after = app.text_of("tabs/table/edit_read") or ""
    c.check("an edited cell reaches the screen", cells and after != before, f"{before!r} → {after!r}")

    # --- shell: a value kept over a restart
    app.scroll_to_top()
    c.check("the shell tab", tap_text(app, "tabs", "Shell"))
    time.sleep(1.5)
    edit_field(app, "tabs/kept/keep", "Hall 7")
    stored = app.text_of("tabs/kept/stored") or ""
    c.check("a value is kept", "Hall 7" in stored, stored)
    app.open("gallery", cold=True, wait=4)
    tap_text(app, "tabs", "Shell")
    time.sleep(1.5)
    stored = app.text_of("tabs/kept/stored") or ""
    c.check("… and is there after a restart", "Hall 7" in stored, stored)
    app.tap("tabs/kept/forget")
    time.sleep(0.8)

    crashes = app.crashes()
    c.check("no crash", not crashes, crashes[:3])
    return c.done()


if __name__ == "__main__":
    sys.exit(main())

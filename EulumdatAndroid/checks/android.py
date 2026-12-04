"""Drive the Android app on a device or an emulator through adb.

Standard library only. The app exposes its nodes' ids as resource ids
(Compose test tags), so `uiautomator dump` lists every node of a screen with
its place on the screen; checks find nodes by id, as the web's checks do.

    from android import App
    app = App()
    app.open("gallery")
    app.tap("tabs/buttons/plain")
"""

import os
import re
import shlex
import subprocess
import time
import xml.etree.ElementTree as ET

SDK = os.environ.get("ANDROID_HOME", os.path.expanduser("~/Library/Android/sdk"))
ADB = os.path.join(SDK, "platform-tools", "adb")
PACKAGE = "eu.trahe.eulumdat"
ACTIVITY = f"{PACKAGE}/.MainActivity"
BOUNDS = re.compile(r"\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]")


class Node:
    """A node on the screen: its id, text and bounds (pixels)."""

    def __init__(self, el):
        self.id = el.get("resource-id", "")
        self.text = el.get("text", "") or ""
        self.desc = el.get("content-desc", "") or ""
        self.checked = el.get("checked") == "true"
        self.enabled = el.get("enabled") != "false"
        m = BOUNDS.match(el.get("bounds", ""))
        self.x1, self.y1, self.x2, self.y2 = (int(v) for v in m.groups()) if m else (0, 0, 0, 0)
        self.texts = []  # every text inside it

    @property
    def centre(self):
        return (self.x1 + self.x2) // 2, (self.y1 + self.y2) // 2

    @property
    def visible(self):
        return self.x2 > self.x1 and self.y2 > self.y1

    def __repr__(self):
        return f"<{self.id} {self.text!r} [{self.x1},{self.y1}][{self.x2},{self.y2}]>"


class App:
    def __init__(self, serial=None):
        self.serial = serial
        size = self.shell("wm", "size").strip().split()[-1]
        self.width, self.height = (int(v) for v in size.split("x"))

    # ---- adb

    def adb(self, *args, binary=False):
        cmd = [ADB] + (["-s", self.serial] if self.serial else []) + list(args)
        out = subprocess.run(cmd, check=True, capture_output=True)
        return out.stdout if binary else out.stdout.decode(errors="replace")

    def shell(self, *args):
        # one command line for the device's shell: every argument quoted
        return self.adb("shell", " ".join(shlex.quote(a) for a in args))

    # ---- the app

    def install(self, apk):
        self.adb("install", "-r", apk)

    def open(self, route, link="", cold=False, wait=1.5):
        """Show a screen by its route (`cold`: the app started anew)."""
        args = ["am", "start"] + (["-S"] if cold else ["-f", "0x20000000"])
        args += ["-n", ACTIVITY, "--es", "route", route, "--es", "link", link]
        self.shell(*args)
        time.sleep(wait)

    def crashes(self):
        """Lines of the log that say the app died."""
        log = self.adb("logcat", "-d", "-v", "brief")
        return [l for l in log.splitlines() if "FATAL" in l or ("F libc" in l and PACKAGE in l)]

    def clear_log(self):
        self.adb("logcat", "-c")

    # ---- what is on the screen

    def dump(self):
        """Every node with an id: id → Node (texts below it gathered)."""
        for _ in range(3):
            self.shell("uiautomator", "dump", "/sdcard/ui.xml")
            xml = self.adb("exec-out", "cat", "/sdcard/ui.xml", binary=True)
            try:
                root = ET.fromstring(xml)
                break
            except ET.ParseError:
                time.sleep(0.5)
        else:
            raise RuntimeError("no UI dump")
        nodes = {}

        def walk(el, owners):
            node = Node(el)
            here = owners
            if node.id:
                nodes.setdefault(node.id, node)
                here = owners + [nodes[node.id]]
            if node.text or node.desc:
                for o in here:
                    o.texts.append(node.text or node.desc)
            for child in el:
                walk(child, here)

        walk(root, [])
        return nodes

    def node(self, node_id, swipes=14, scroll=True):
        """A node by id, scrolled into sight (down first, then up); None when it is not there."""
        bottom = self.height - 160
        direction = "down"
        if scroll and node_id not in self.dump():
            self.scroll_to_top()
        for _ in range(swipes + 1):
            nodes = self.dump()
            n = nodes.get(node_id)
            if n and n.visible and n.y1 >= 220 and n.y2 <= bottom:
                return n
            if n and n.visible and n.y2 - n.y1 > bottom - 220:
                return n  # taller than the screen: as it is
            if not scroll:
                return n
            if n and n.y2 > bottom:
                self.scroll_by(min(n.y2 - bottom + 60, self.height // 3))
            elif n and n.y1 < 220:
                self.scroll_by(-min(220 - n.y1 + 60, self.height // 3))
            elif direction == "down":
                before = self.adb("exec-out", "screencap", "-p", binary=True)
                self.swipe_up()
                if self.adb("exec-out", "screencap", "-p", binary=True) == before:
                    direction = "up"  # the end of the page
            else:
                self.swipe_down()
        return None

    def scroll_to_top(self, most=12):
        """Back to the top of the page (until it moves no more)."""
        for _ in range(most):
            before = self.adb("exec-out", "screencap", "-p", binary=True)
            self.drag(self.width // 2, int(self.height * 0.3), self.width // 2, int(self.height * 0.85), 250)
            time.sleep(0.6)
            if self.adb("exec-out", "screencap", "-p", binary=True) == before:
                return

    def scroll_by(self, dy):
        """Move the page by about `dy` pixels (positive: further down the page)."""
        x = self.width // 2
        y0 = self.height // 2
        self.drag(x, y0 + dy // 2, x, y0 - dy // 2, 900)
        time.sleep(0.4)

    def text_of(self, node_id):
        n = self.node(node_id)
        return " ".join(n.texts) if n else None

    # ---- input

    def tap_at(self, x, y):
        self.shell("input", "tap", str(x), str(y))

    def tap(self, node_id, dx=0, dy=0):
        n = self.node(node_id)
        if not n:
            raise AssertionError(f"no node {node_id}")
        x, y = n.centre
        self.tap_at(x + dx, y + dy)
        return n

    def drag(self, x1, y1, x2, y2, ms=600):
        self.shell("input", "swipe", str(x1), str(y1), str(x2), str(y2), str(ms))

    def swipe_up(self):
        """Further down the page (slow: no fling)."""
        self.scroll_by(int(self.height * 0.35))

    def swipe_down(self):
        """Back up the page."""
        self.scroll_by(-int(self.height * 0.35))

    def type(self, text):
        # `input text` takes %s for a space
        self.shell("input", "text", text.replace(" ", "%s"))

    def key(self, name):
        self.shell("input", "keyevent", name)

    def keyboard_shown(self):
        return "mInputShown=true" in self.shell("dumpsys", "input_method")

    def hide_keyboard(self):
        """Close the soft keyboard when it is up (Back would otherwise leave the screen)."""
        if self.keyboard_shown():
            self.key("KEYCODE_BACK")
            time.sleep(0.4)

    def screenshot(self, path):
        png = self.adb("exec-out", "screencap", "-p", binary=True)
        with open(path, "wb") as f:
            f.write(png)
        return path


class Checks:
    """Counts what passed and failed, as the web's checks print them."""

    def __init__(self, name):
        self.name = name
        self.passed = 0
        self.failed = []

    def check(self, what, ok, detail=""):
        if ok:
            self.passed += 1
            print(f"  ✓ {what}")
        else:
            self.failed.append(what)
            print(f"  ✗ {what} {detail}")
        return ok

    def done(self):
        print(f"{self.name}: {self.passed} passed, {len(self.failed)} failed")
        return 0 if not self.failed else 1

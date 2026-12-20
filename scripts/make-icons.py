#!/usr/bin/env python3
"""The Candelabra icon for every shell, from one drawing (the mark of
assets/candelabra-logo.jpg: a polar diagram with a batwing distribution).

Writes (needs rsvg-convert; macOS `iconutil` for the .icns):
  assets/candelabra-icon.svg                      the whole icon (master)
  EulumdatApp/…/AppIcon.appiconset/               iOS / macOS app
  EulumdatAndroid/app/src/main/res/               adaptive + legacy launcher icons
  EulumdatHarmonyOS/Eulumdat/…/media/             layered image, start icon
  crates/candelabra-desktop/assets/icon.png, .icns  window icon, macOS bundle
  crates/eulumdat-wasm/src/static/favicon.svg, landing/img/favicon.svg

Run again after changing the drawing; the outputs are committed.
"""
import math
import os
import shutil
import subprocess
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
S = 1024


def mark(cx, cy, k):
    """The mark, its grid circle of radius 380·k around (cx, cy)."""
    r = 380 * k
    grid = "".join(f'<circle cx="{cx}" cy="{cy}" r="{r * i / 4:.1f}"/>' for i in range(1, 5))
    for a in range(0, 360, 30):
        x, y = cx + r * math.cos(math.radians(a)), cy + r * math.sin(math.radians(a))
        grid += f'<line x1="{cx}" y1="{cy}" x2="{x:.1f}" y2="{y:.1f}"/>'

    def lobe(angle):
        length, width = 330 * k, 100 * k
        return (
            f'<ellipse cx="{cx}" cy="{cy + length / 2:.1f}" rx="{width:.1f}" ry="{length / 2:.1f}" '
            f'transform="rotate({angle} {cx} {cy})"/>'
        )

    def star(a, b):
        pts = [(0, -a), (b, -b), (a, 0), (b, b), (0, a), (-b, b), (-a, 0), (-b, -b)]
        return "M" + " L".join(f"{cx + x:.1f} {cy + y:.1f}" for x, y in pts) + " Z"

    return f"""  <g fill="none" stroke="#8b95a5" stroke-opacity="0.55" stroke-width="{5 * k:.1f}">{grid}</g>
  <circle cx="{cx}" cy="{cy + 150 * k:.1f}" r="{150 * k:.1f}" fill="none" stroke="#56b9d6" stroke-width="{12 * k:.1f}"/>
  <g fill="#e8ad45" fill-opacity="0.38" stroke="#f0b95a" stroke-width="{12 * k:.1f}" stroke-linejoin="round">
    {lobe(52)}{lobe(-52)}
  </g>
  <circle cx="{cx}" cy="{cy}" r="{90 * k:.1f}" fill="url(#glow)"/>
  <path d="{star(34 * k, 9 * k)}" fill="#fffaf0"/>
"""


DEFS = """  <defs>
    <radialGradient id="bg" cx="50%" cy="42%" r="75%">
      <stop offset="0" stop-color="#25303f"/><stop offset="1" stop-color="#161d28"/>
    </radialGradient>
    <radialGradient id="glow" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#fff6dc" stop-opacity="0.95"/>
      <stop offset="0.25" stop-color="#f4c869" stop-opacity="0.45"/>
      <stop offset="1" stop-color="#f4c869" stop-opacity="0"/>
    </radialGradient>
  </defs>
"""


def svg(body, clip=""):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {S} {S}" width="{S}" height="{S}">\n'
        "  <!-- Candelabra icon: a polar diagram with a batwing distribution (scripts/make-icons.py) -->\n"
        f"{DEFS}{clip}{body}</svg>\n"
    )


BACKGROUND = f'  <rect width="{S}" height="{S}" fill="url(#bg)"/>\n'
# the whole icon (square: the platform rounds it)
FULL = svg(BACKGROUND + mark(512, 470, 1.0))
# the mark alone, inside the middle 61 % (adaptive / layered icons are cropped)
FOREGROUND = svg(mark(512, 490, 0.78))
# round: the whole icon in a circle
ROUND = svg(
    f'  <g clip-path="url(#round)">\n{BACKGROUND}{mark(512, 480, 0.86)}  </g>\n',
    f'  <clipPath id="round"><circle cx="512" cy="512" r="512"/></clipPath>\n',
)
# rounded square (favicons, the desktop window, the Mac bundle)
ROUNDED = svg(
    f'  <g clip-path="url(#rounded)">\n{BACKGROUND}{mark(512, 470, 1.0)}  </g>\n',
    f'  <clipPath id="rounded"><rect width="{S}" height="{S}" rx="224"/></clipPath>\n',
)


def write(path, text):
    path = os.path.join(ROOT, path)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        f.write(text)
    return path


def png(source, path, size):
    path = os.path.join(ROOT, path)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size), source, "-o", path], check=True)
    return path


def flat(path):
    """Without an alpha channel (the App Store refuses one in the 1024 icon)."""
    subprocess.run(["sips", "-s", "format", "jpeg", path, "--out", path + ".jpg"], check=True, capture_output=True)
    subprocess.run(["sips", "-s", "format", "png", path + ".jpg", "--out", path], check=True, capture_output=True)
    os.remove(path + ".jpg")


def main():
    tmp = tempfile.mkdtemp()
    src = {}
    for name, text in [("full", FULL), ("fg", FOREGROUND), ("round", ROUND), ("rounded", ROUNDED)]:
        src[name] = os.path.join(tmp, name + ".svg")
        with open(src[name], "w") as f:
            f.write(text)
    bg = os.path.join(tmp, "bg.svg")
    with open(bg, "w") as f:
        f.write(svg(BACKGROUND))

    write("assets/candelabra-icon.svg", FULL)

    # Apple
    apple = "EulumdatApp/EulumdatApp/Assets.xcassets/AppIcon.appiconset"
    write(f"{apple}/icon.svg", FULL)
    for size in (16, 32, 64, 128, 256, 512, 1024):
        p = png(src["full"], f"{apple}/icon_{size}x{size}.png", size)
        if size == 1024:
            flat(p)

    # Android: adaptive (foreground 108 dp, background colour) and legacy
    res = "EulumdatAndroid/app/src/main/res"
    for density, scale in [("mdpi", 1), ("hdpi", 1.5), ("xhdpi", 2), ("xxhdpi", 3), ("xxxhdpi", 4)]:
        png(src["fg"], f"{res}/mipmap-{density}/ic_launcher_foreground.png", round(108 * scale))
        png(src["rounded"], f"{res}/mipmap-{density}/ic_launcher.png", round(48 * scale))
        png(src["round"], f"{res}/mipmap-{density}/ic_launcher_round.png", round(48 * scale))

    # HarmonyOS: layered image and the start window's icon
    for media in ("AppScope/resources/base/media", "entry/src/main/resources/base/media"):
        base = f"EulumdatHarmonyOS/Eulumdat/{media}"
        flat(png(bg, f"{base}/background.png", 1024))
        png(src["fg"], f"{base}/foreground.png", 1024)
    flat(png(src["full"], "EulumdatHarmonyOS/Eulumdat/entry/src/main/resources/base/media/startIcon.png", 1024))

    # desktop: the window's icon and the Mac bundle's
    desk = "crates/candelabra-desktop/assets"
    png(src["rounded"], f"{desk}/icon.png", 256)
    if shutil.which("iconutil"):
        iconset = os.path.join(tmp, "Candelabra.iconset")
        os.makedirs(iconset)
        # (macOS icons sit in 824 of 1024 with a margin)
        mac = os.path.join(tmp, "mac.svg")
        with open(mac, "w") as f:
            f.write(
                f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {S} {S}" width="{S}" height="{S}">'
                f'<image href="rounded.svg" x="100" y="100" width="824" height="824"/></svg>'
            )
        big = os.path.join(tmp, "mac.png")
        inner = os.path.join(tmp, "inner.png")
        subprocess.run(["rsvg-convert", "-w", "824", "-h", "824", src["rounded"], "-o", inner], check=True)
        subprocess.run(
            ["magick", "-size", "1024x1024", "xc:none", inner, "-gravity", "center", "-composite", big], check=True
        )
        for size in (16, 32, 128, 256, 512):
            for scale in (1, 2):
                name = f"icon_{size}x{size}{'@2x' if scale == 2 else ''}.png"
                subprocess.run(
                    ["sips", "-z", str(size * scale), str(size * scale), big, "--out", os.path.join(iconset, name)],
                    check=True,
                    capture_output=True,
                )
        subprocess.run(
            ["iconutil", "-c", "icns", iconset, "-o", os.path.join(ROOT, desk, "Candelabra.icns")], check=True
        )

    # web
    write("crates/eulumdat-wasm/src/static/favicon.svg", ROUNDED)
    write("crates/eulumdat-wasm/landing/img/favicon.svg", ROUNDED)
    shutil.rmtree(tmp)
    print("icons written")


if __name__ == "__main__":
    main()

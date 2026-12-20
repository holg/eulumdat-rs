"""Every colour of the app comes from the theme: a theme file that sets every colour token to
another value is worn, each tool is opened in the light and the dark appearance, and whatever is
still drawn in a usual value of a token is reported (a colour built into a picture, a plan, a
control). What is meant to keep its colours (false colours of measured values, photographs, sky
pictures) does not use the tokens' values, so it does not show up; the few places that may keep a
usual value are named in ALLOWED with the reason. The served build's theme file is put back.

    python3 crates/eulumdat-wasm/checks/theme_sweep.py [light|dark] [tab …] [--shots] [--list]
"""
import colorsys, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import browser

APP = os.path.join(browser.ROOT, "crates/eulumdat-wasm/dist/app")
STYLES = os.path.join(browser.ROOT, "crates/eulumdat-wasm/src/static/styles.css")
SHOTS = "--shots" in sys.argv
# only pictures of the usual look (no theme worn, nothing checked): to see that pictures are as they were
USUAL = "--usual" in sys.argv
LIST = "--list" in sys.argv
args = [a for a in sys.argv[1:] if not a.startswith("--")]
MODES = [a for a in args if a in ("light", "dark")] or ["light", "dark"]
ONLY = [a for a in args if a not in ("light", "dark")]
fails = []

S = "sample=demo-led-3000k"
TABS = [
    ("overview", "/app/"),
    ("info", f"/app/#tab=info&{S}"),
    ("diagrams", f"/app/#tab=diagrams&{S}"),
    ("cartesian", f"/app/#tab=cartesian&{S}"),
    ("3d", f"/app/#tab=3d&{S}"),
    ("heatmap", f"/app/#tab=heatmap&{S}"),
    ("cone", f"/app/#tab=cone&{S}"),
    ("isolux", f"/app/#tab=isolux&{S}"),
    ("bug", f"/app/#tab=bug&{S}"),
    ("lcs", f"/app/#tab=lcs&{S}"),
    ("intensity", f"/app/#tab=intensity&{S}"),
    ("validation", f"/app/#tab=validation&{S}"),
    ("compare", f"/app/#tab=compare&{S}&compare=road-luminaire"),
    ("sensor-compare", "/app/#tab=compare&cmpkind=sensors&sa=demo0&sb=demo2"),
    ("bim", f"/app/#tab=bim&{S}"),
    ("gldf", f"/app/#tab=gldf&{S}"),
    ("spectral", f"/app/#tab=spectral&{S}"),
    ("metrics", f"/app/#tab=spectral&{S}&spectralview=metrics"),
    ("colour", f"/app/#tab=spectral&{S}&spectralview=colour-quality"),
    ("hue", f"/app/#tab=spectral&{S}&spectralview=tm30-hue"),
    ("weighting", f"/app/#tab=spectral&{S}&spectralview=weighting"),
    ("weighting-compare", f"/app/#tab=spectral&{S}&spectralview=weighting&wcmp=1"),
    ("greenhouse", "/app/#tab=greenhouse-tab&sample=tm-33-23-horticultural-led"),
    ("spectrum-lab", f"/app/#tab=spectrum-lab&{S}"),
    ("goniosim", f"/app/#tab=goniosim&{S}"),
    ("daylight", f"/app/#tab=daylight&{S}"),
    ("street", "/app/#tab=street&sample=road-luminaire"),
    ("outdoor", "/app/#designer?sample=road-luminaire"),
    ("interior", f"/app/#interior?preset=2&{S}&sensor=demo0&view=heatmap"),
    ("interior-emergency", f"/app/#interior?preset=2&{S}&sensor=none&em=1&eml=route&emr=1,4;9,4~2&emview=1&view=section"),
    ("interior-3d", f"/app/#interior?preset=2&{S}&sensor=none&view=3d"),
    ("floor", "/app/#interior?floor=1"),
    ("sensor", "/app/#tab=sensor&sensor=demo"),
    ("light-scene", f"/app/#tab=light-scene&{S}"),
    ("lisp", f"/app/#tab=lisp&{S}"),
    ("theme", "/app/#tab=theme"),
    ("quiz", "/app/?screen=quiz"),
    ("gallery", "/app/?screen=gallery"),
    ("landing", "/"),
]

# (tab or "*", part of the place) → why a usual value may stay there
ALLOWED = [
    ("theme", "", "the theme editor shows the usual look's own values as choices"),
    ("gallery", "ui-swatch", "the gallery's own example colours"),
]


def tokens():
    """The colour tokens of the stylesheet: {mode: {name: value}} (root = both)."""
    text = open(STYLES, encoding="utf-8").read()
    text = text[text.index("tokens:start"):text.index("/* tokens:end */")]
    text = text[text.index("*/") + 2:]
    out = {"light": {}, "dark": {}, "root": {}}
    for sel, body in re.findall(r"([^{}]+)\{([^{}]*)\}", text):
        sel = re.sub(r"/\*.*?\*/", "", sel, flags=re.S).strip()
        mode = "light" if ".theme-light" in sel else "dark" if ".theme-dark" in sel else "root" if sel == ":root" else None
        if mode is None:
            continue
        for name, value in re.findall(r"(--[a-z0-9-]+)\s*:\s*([^;]+);", body):
            out[mode][name] = re.sub(r"/\*.*?\*/", "", value).strip()
    return out


def rgba_of(value):
    v = value.strip()
    m = re.fullmatch(r"#([0-9a-fA-F]{6})", v)
    if m:
        h = m.group(1)
        return int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), 1.0
    m = re.fullmatch(r"#([0-9a-fA-F]{3})", v)
    if m:
        h = m.group(1)
        return int(h[0] * 2, 16), int(h[1] * 2, 16), int(h[2] * 2, 16), 1.0
    m = re.fullmatch(r"rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([0-9.]+)\s*)?\)", v)
    if m:
        return int(m.group(1)), int(m.group(2)), int(m.group(3)), float(m.group(4) or 1)
    return None


def other(r, g, b):
    """Another colour of the same lightness: the hue turned, greys tinted."""
    h, l, s = colorsys.rgb_to_hls(r / 255, g / 255, b / 255)
    if s < 0.12:
        h, s = 0.09, 0.55
        l = min(max(l, 0.08), 0.93)
    else:
        h = (h + 0.42) % 1.0
    r2, g2, b2 = colorsys.hls_to_rgb(h, l, s)
    return round(r2 * 255), round(g2 * 255), round(b2 * 255)


def css(r, g, b, a):
    return f"rgb({r}, {g}, {b})" if a >= 1 else f"rgba({r}, {g}, {b}, {a:g})"


def other2(r, g, b):
    """A third colour: another turn of the hue, the lightness nudged so greys differ from `other`."""
    h, l, s = colorsys.rgb_to_hls(r / 255, g / 255, b / 255)
    if s < 0.12:
        h, s = 0.58, 0.5
        l = min(max(l + (0.05 if l < 0.5 else -0.05), 0.1), 0.9)
    else:
        h = (h + 0.71) % 1.0
        l = min(max(l + (0.04 if l < 0.5 else -0.04), 0.05), 0.95)
    r2, g2, b2 = colorsys.hls_to_rgb(h, l, s)
    return round(r2 * 255), round(g2 * 255), round(b2 * 255)


def themes():
    """The loud theme file; a second one to put on top of it; per mode the usual accent's colours."""
    t = tokens()
    first, second, accents = [], [], {"light": [], "dark": []}
    # (as the stylesheet: the light block is also the root's, so a token the dark block leaves out holds there too)
    for mode, sel in (("light", ":root, .theme-light"), ("dark", ".theme-dark"), ("root", ":root")):
        one, two = [], []
        for name, value in t[mode].items():
            c = rgba_of(value)
            if c is None:
                continue
            r, g, b, a = c
            one.append(f"  {name}: {css(*other(r, g, b), a)};")
            two.append(f"  {name}: {css(*other2(r, g, b), a)};")
            if name in ("--primary-color", "--primary-hover", "--tab-active") and mode != "root":
                accents[mode].append(css(r, g, b, a))
        first.append(sel + " {\n" + "\n".join(one) + "\n}")
        # (the app's root carries the appearance's class: as specific as the theme file's rule, later)
        again = {"root": "html:root", "light": "html:root, .theme-light.theme-light", "dark": ".theme-dark.theme-dark"}[mode]
        second.append(again + " {\n" + "\n".join(two) + "\n}")
    # the optional tokens of data colours (pictures' categories, by hue family)
    data = ["red", "orange", "yellow", "green", "cyan", "blue", "purple", "pink"]
    first.append(":root { " + " ".join(f"--data-{n}: hsl({(i * 45 + 20) % 360}, 70%, 40%);" for i, n in enumerate(data)) + " }")
    second.append("html:root { " + " ".join(f"--data-{n}: hsl({(i * 45 + 200) % 360}, 60%, 50%);" for i, n in enumerate(data)) + " }")
    first.append(":root { --font-family: Georgia, serif; }")
    return "\n".join(first) + "\n", "\n".join(second) + "\n", accents


# Every element's colours under the theme worn, then under a second one put on top in place: what
# did not change is not the theme's. Reported: text, large grounds, and lines without colour
# (greys: frames, grids, axes); a saturated mark that stays is data (a curve, a category, a false
# colour) and is only counted. A built-in copy of the usual accent is reported wherever it is.
SCAN = """(async () => {
  const usual = %s, second = %s;
  const grey = c => { const m = c.match(/rgba?\\((\\d+), (\\d+), (\\d+)(?:, ([0-9.]+))?\\)/); if (!m) return null;
    const [r, g, b] = [+m[1], +m[2], +m[3]]; return {chroma: Math.max(r, g, b) - Math.min(r, g, b), alpha: m[4] === undefined ? 1 : +m[4]}; };
  const place = el => {
    let where = el.tagName.toLowerCase();
    const cls = typeof el.className === 'string' ? el.className : (el.className && el.className.baseVal) || '';
    if (cls) where += '.' + cls.trim().split(/\\s+/)[0];
    if (el.closest('svg') && el.tagName.toLowerCase() !== 'svg') where = 'svg ' + where;
    const host = el.closest('[data-node]'); if (host) where += ' @' + host.dataset.node;
    else { const named = el.parentElement && el.parentElement.closest('[class]'); if (named) where += ' in .' + String(named.className.baseVal === undefined ? named.className : named.className.baseVal).trim().split(/\\s+/)[0]; }
    return where; };
  const read = () => { const out = [];
    for (const el of document.querySelectorAll('body *')) {
      const c = getComputedStyle(el); if (c.display === 'none' || c.visibility === 'hidden' || +c.opacity === 0) continue;
      const r = el.getBoundingClientRect(); if (r.width < 2 || r.height < 2) continue;
      const area = r.width * r.height, tag = el.tagName.toLowerCase();
      if (el.closest('svg')) {
        if (tag === 'svg' || tag === 'g' || tag === 'defs' || el.closest('defs') || el.closest('[data-colours=own]')) continue;
        const text = tag === 'text' || tag === 'tspan';
        if (c.fill !== 'none' && +c.fillOpacity !== 0 && tag !== 'line' && tag !== 'polyline') out.push([el, text ? 'text' : 'fill', c.fill, area]);
        if (c.stroke !== 'none' && parseFloat(c.strokeWidth) > 0 && +c.strokeOpacity !== 0) out.push([el, 'stroke', c.stroke, area]);
      } else {
        if ([...el.childNodes].some(n => n.nodeType === 3 && n.textContent.trim())) out.push([el, 'text', c.color, area]);
        if (c.backgroundColor !== 'rgba(0, 0, 0, 0)' && tag !== 'img' && tag !== 'canvas') out.push([el, 'ground', c.backgroundColor, area]);
        if (parseFloat(c.borderTopWidth) > 0 && c.borderTopStyle !== 'none') out.push([el, 'border', c.borderTopColor, area]);
      } }
    return out; };
  const before = read();
  const style = document.createElement('style'); style.textContent = second; document.head.appendChild(style);
  await new Promise(r => setTimeout(r, 700));   // (colours that change with a transition)
  const after = new Map(); for (const [el, kind, colour] of read()) after.set(el, (after.get(el) || '') + kind + '=' + colour + ';');
  style.remove();
  const found = {}; let data = 0;
  for (const [el, kind, colour, area] of before) {
    if (!(after.get(el) || '').includes(kind + '=' + colour + ';')) continue;     // it followed the theme
    const g = grey(colour); if (!g || g.alpha === 0) continue;
    // white text lies on a colour; a line that lets its ground through is a halo or an isoline on false colours
    if (kind === 'text' && colour === 'rgb(255, 255, 255)') continue;
    if ((kind === 'stroke' || kind === 'border') && g.alpha < 1 && !usual.includes(colour)) { data += 1; continue; }
    const accent = usual.includes(colour);
    const structural = kind === 'text' || ((kind === 'ground' || kind === 'fill') && area > 20000 && g.alpha > 0.5 && g.chroma <= 44) || ((kind === 'stroke' || kind === 'border') && g.chroma <= 44 && area > 3000);
    // text in a colour of its own is a label of data (a curve's name in the curve's colour)
    if (kind === 'text' && g.chroma > 60 && !accent) { data += 1; continue; }
    if (!structural && !accent) { data += 1; continue; }
    const key = (accent ? 'the usual accent' : colour) + ' as ' + kind + ' in ' + place(el);
    const f = found[key] || (found[key] = {n: 0, area: 0}); f.n += 1; f.area = Math.max(f.area, Math.round(area)); }
  return JSON.stringify({found, data});
})()"""


def put(name, text):
    browser.put_file("app/" + name, text)


def scan(p, js):
    r = p.send("Runtime.evaluate", {"expression": js, "returnByValue": True, "awaitPromise": True}, timeout=60)
    return r.get("result", {}).get("value")


def allowed(tab, key):
    return any((t in ("*", tab)) and part in key for t, part, _ in ALLOWED)


def run():
    theme, second, accents = themes()
    put("theme.css", "" if USUAL else theme)
    for mode in MODES:
        print(f"== {mode}")
        for name, url in TABS:
            if ONLY and name not in ONLY:
                continue
            if name == "landing" and not browser.LOCAL and "landing" not in ONLY:
                continue
            p = browser.Page("wide", "en", viewport=(1400, 1100))
            p.send("Page.addScriptToEvaluateOnNewDocument", {"source": "try { localStorage.setItem('eulumdat_theme', %s); } catch (e) {}" % json.dumps(mode)})
            p.open(url, settle=8)
            p.pump(2.5)
            # (the loud theme must be the one worn, or nothing below means anything)
            worn = p.ev("(() => { const i = document.createElement('i'); i.style.color = 'var(--primary-color)'; (document.querySelector('.theme-light, .theme-dark') || document.body).appendChild(i); const c = getComputedStyle(i).color; i.remove(); return c; })()")
            if not USUAL and name != "landing" and worn in accents[mode] + [""]:
                sys.exit(f"{name}: the page does not wear the check's theme ({worn!r}): is theme.css served from beside the app?")
            if USUAL:
                p.shot(f"usual_{mode}_{name}.png")
                p.close()
                continue
            got = json.loads(scan(p, SCAN % (json.dumps(accents[mode]), json.dumps(second))) or "{}")
            found, data = got.get("found", {}), got.get("data", 0)
            # the page from top to bottom
            p.ev("window.scrollTo(0, document.body.scrollHeight)")
            p.pump(0.6)
            if SHOTS:
                p.ev("window.scrollTo(0, 0)")
                p.pump(0.3)
                p.shot(f"theme_sweep_{mode}_{name}.png")
            errors = [e for e in p.page_errors() if "theme" in e.lower()]
            p.close()
            left = {k: v for k, v in found.items() if not allowed(name, k)}
            ok = not left and not errors
            print(("  ok   " if ok else "  FAIL ") + f"{name}: every colour from the theme" + ("" if ok else f"  [{len(left)} places]") + f"  ({data} marks keep a colour of their own)")
            if not ok:
                fails.append(f"{mode} {name}")
                for k, v in sorted(left.items(), key=lambda kv: -kv[1]["area"])[: (40 if LIST else 6)]:
                    print(f"         {v['n']:3d}×  {k}  ({v['area']} px²)")
                for e in errors[:2]:
                    print("         " + e)


if __name__ == "__main__":
    browser.ensure_site()
    kept = browser.read_file("app/theme.css")
    try:
        run()
    finally:
        put("theme.css", kept)
    if USUAL:
        print("pictures of the usual look: tmp/checks/usual_<mode>_<page>.png")
        sys.exit(0)
    print("\n" + ("ok: every colour comes from the theme" if not fails else f"FAILED: {len(fails)} pages: {fails}"))
    sys.exit(1 if fails else 0)

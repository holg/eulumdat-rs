"""Used by scripts/dev-web.sh: make a served index.html accept a web app
bundle and a stylesheet that were replaced in place.

A full build writes `integrity="sha384-…"` on the links that load the
app's JS, wasm and stylesheet. The fast development build replaces those
files, so the hashes no longer match and the browser refuses them (a blank
or unstyled page): the attributes are dropped. The file names stay the
same, so the browser could also reuse what it has from the previous
content: every build stamps the URLs with `?dev=<stamp>`. The next full
build writes index.html anew.

    python3 scripts/dev-web-unpin.py crates/eulumdat-wasm/dist/app/index.html <stamp>
"""
import re
import sys

path, stamp = sys.argv[1], sys.argv[2]
with open(path, encoding="utf-8") as f:
    page = f.read()
replaced = r"(?:eulumdat-wasm-[0-9a-f]+(?:_bg)?\.(?:js|wasm)|styles-[0-9a-f]+\.css)"
out = re.sub(rf'(<link[^>]*{replaced}[^>]*?) integrity="[^"]*"', r"\1", page)
out = re.sub(rf"({replaced})(?:\?dev=\d+)?", rf"\1?dev={stamp}", out)
# the theme file's link, for a page written by a full build older than it
if 'href="theme.css"' not in out:
    out = re.sub(
        r'(<link[^>]*styles-[0-9a-f]+\.css[^>]*>)',
        r'\1<link rel="stylesheet" href="theme.css">',
        out,
        count=1,
    )
if out != page:
    with open(path, "w", encoding="utf-8") as f:
        f.write(out)

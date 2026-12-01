"""Used by scripts/dev-web.sh: make a served index.html accept a web app
bundle that was replaced in place.

A full build writes `integrity="sha384-…"` on the links that preload the
app's JS and wasm. The fast development build replaces those two files, so
the hashes no longer match and the browser refuses them (a blank page):
the attributes are dropped. The file names stay the same, so the browser
could also reuse what it compiled from the previous content: every build
stamps the two URLs with `?dev=<stamp>`. The next full build writes
index.html anew.

    python3 scripts/dev-web-unpin.py crates/eulumdat-wasm/dist/app/index.html <stamp>
"""
import re
import sys

path, stamp = sys.argv[1], sys.argv[2]
with open(path, encoding="utf-8") as f:
    page = f.read()
bundle = r"eulumdat-wasm-[0-9a-f]+(?:_bg)?\.(?:js|wasm)"
out = re.sub(rf'(<link[^>]*{bundle}[^>]*?) integrity="[^"]*"', r"\1", page)
out = re.sub(rf"({bundle})(?:\?dev=\d+)?", rf"\1?dev={stamp}", out)
if out != page:
    with open(path, "w", encoding="utf-8") as f:
        f.write(out)

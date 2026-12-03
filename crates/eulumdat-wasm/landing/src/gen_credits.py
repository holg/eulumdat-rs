"""The credits of the Skyglow demo's Burg Vischering scene as data for the
native apps (crates/eulumdat-app/data/vischering_credits.json), read from the
web's credits page (crates/eulumdat-wasm/landing/vischering-credits.html),
which stays the source. Run after changing that page; a test of
eulumdat-app keeps the two equal.

    python3 crates/eulumdat-wasm/landing/src/gen_credits.py
"""
import html
import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[4]
PAGE = ROOT / "crates/eulumdat-wasm/landing/vischering-credits.html"
OUT = ROOT / "crates/eulumdat-app/data/vischering_credits.json"


def text(fragment: str) -> str:
    return re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", "", fragment))).strip()


def main() -> None:
    page = PAGE.read_text(encoding="utf-8")
    paragraphs = re.findall(r"<p>(.*?)</p>", page, re.S)
    photos = []
    for row in re.findall(r"<tr>(.*?)</tr>", page, re.S):
        cells = re.findall(r"<td>(.*?)</td>", row, re.S)
        if len(cells) != 3:
            continue
        link = re.search(r'href="([^"]+)"', cells[0])
        photos.append(
            {
                "photo": text(cells[0]),
                "url": html.unescape(link.group(1)) if link else "",
                "author": text(cells[1]),
                "licence": text(cells[2]),
            }
        )
    data = {"about": [text(p) for p in paragraphs], "photos": photos}
    OUT.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"{OUT.relative_to(ROOT)}: {len(photos)} photos")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Fetch the text-recognition models the web app serves for pictures of
datasheets (Data tab of the chart dialog) into
crates/eulumdat-wasm/src/static/ocr/ (git-ignored, 21 MB; the build copies
it to dist/app/ocr/).

PP-OCRv5 mobile detection and Chinese/English recognition, ONNX, from
PaddlePaddle's Hugging Face repositories, Apache-2.0. The recognition
dictionary is written out of the model's inference.yml as dict.txt (one
entry per line; the app's CTC index = line number + 1). A copy of the
Apache-2.0 text and a NOTICE go next to the models.

    python3 scripts/fetch-ocr-models.py [--licence-from PATH]

--licence-from: a local copy of the Apache-2.0 text (any crate's
LICENSE-APACHE in ~/.cargo/registry); without it the text is fetched from
apache.org.
"""
import json
import os
import sys
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "crates", "eulumdat-wasm", "src", "static", "ocr")
HF = "https://huggingface.co/PaddlePaddle/{repo}/resolve/main/{file}"
FILES = [
    ("PP-OCRv5_mobile_det_onnx", "inference.onnx", "det.onnx"),
    ("PP-OCRv5_mobile_det_onnx", "README.md", "README-det.md"),
    ("PP-OCRv5_mobile_rec_onnx", "inference.onnx", "rec.onnx"),
    ("PP-OCRv5_mobile_rec_onnx", "README.md", "README-rec.md"),
    ("PP-OCRv5_mobile_rec_onnx", "inference.yml", "rec-inference.yml"),
]
NOTICE = """Text recognition models served with Candelabra (candelabra.eu)

det.onnx  PP-OCRv5_mobile_det  (PaddlePaddle, https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det_onnx, inference.onnx)
rec.onnx  PP-OCRv5_mobile_rec  (PaddlePaddle, https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx, inference.onnx)
dict.txt  the recognition dictionary of PP-OCRv5_mobile_rec (character_dict of its inference.yml, one entry per line)

Copyright PaddlePaddle Authors. Licensed under the Apache License, Version 2.0
(LICENSE-Apache-2.0.txt). The models are unchanged; dict.txt is the
dictionary list written out as text. The model cards are README-det.md and
README-rec.md. Source code: PaddleOCR, https://github.com/PaddlePaddle/PaddleOCR
"""


def fetch(url, path):
    with urllib.request.urlopen(url) as r, open(path, "wb") as f:
        f.write(r.read())


def dictionary(yml_path):
    """The character_dict list of the inference.yml: plain YAML scalars
    ('..' with '' for a quote, ".." JSON-like, or bare)."""
    text = open(yml_path, encoding="utf-8").read()
    items = []
    for line in text.split("character_dict:", 1)[1].splitlines():
        if not line.startswith("  - "):
            if line.strip() and not line.startswith("  -"):
                break
            continue
        v = line[4:]
        if len(v) >= 2 and v[0] == "'" and v[-1] == "'":
            v = v[1:-1].replace("''", "'")
        elif len(v) >= 2 and v[0] == '"' and v[-1] == '"':
            v = json.loads(v)
        items.append(v)
    return items


def main():
    os.makedirs(OUT, exist_ok=True)
    for repo, name, local in FILES:
        print("fetching", repo, name)
        fetch(HF.format(repo=repo, file=name), os.path.join(OUT, local))
    items = dictionary(os.path.join(OUT, "rec-inference.yml"))
    with open(os.path.join(OUT, "dict.txt"), "w", encoding="utf-8") as f:
        f.write("".join(c + "\n" for c in items))
    os.remove(os.path.join(OUT, "rec-inference.yml"))
    licence = os.path.join(OUT, "LICENSE-Apache-2.0.txt")
    if "--licence-from" in sys.argv:
        src = sys.argv[sys.argv.index("--licence-from") + 1]
        open(licence, "w").write(open(src).read())
    else:
        fetch("https://www.apache.org/licenses/LICENSE-2.0.txt", licence)
    open(os.path.join(OUT, "NOTICE.txt"), "w").write(NOTICE)
    print(len(items), "dictionary entries; written to", OUT)


if __name__ == "__main__":
    main()

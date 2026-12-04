#!/usr/bin/env python3
"""Put the text-recognition models into crates/eulumdat-wasm/src/static/ocr/
(git-ignored, 6 MB). The web build copies the folder to dist/app/ocr/, the
desktop, Apple, Android and HarmonyOS builds bundle it.

The models are the ones pdf2typst ships, one set for both projects (an
improvement made there is one made here): PaddleOCR PP-OCRv6 tiny text
detection and recognition (Apache-2.0), converted to ONNX by pdf2typst's
crates/pdf2typst-wasm/fetch-models.sh (paddle2onnx, opset 17), with the
recognition dictionary as dict.txt (one character per line; the app's CTC
index = line number + 1).

Taken from the sibling checkout ../pdf2typst when it is there (the models as
they are now there: a change in pdf2typst reaches the next build here), else
fetched from github.com/holg/pdf2typst at PIN. Fetched files must match the
SHA-256 sums in FILES; copied files that do not are taken, with a note to
move PIN and the sums once pdf2typst is pushed (CI and fresh checkouts fetch
PIN).

    python3 scripts/fetch-ocr-models.py [--from PDF2TYPST_CHECKOUT]
"""
import hashlib
import os
import shutil
import sys
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "crates", "eulumdat-wasm", "src", "static", "ocr")
SIBLING = os.path.join(os.path.dirname(ROOT), "pdf2typst")
MODELS = "crates/pdf2typst-wasm/pdf2typst/models"
PIN = "245249d5892620e2108d258c591661a573291901"
RAW = "https://raw.githubusercontent.com/holg/pdf2typst/{pin}/{path}"
# file in pdf2typst -> (file here, SHA-256 at PIN)
FILES = {
    f"{MODELS}/det.onnx": ("det.onnx", "7603ac05a98aef4f7284517b9210c09f37352debd1183511645e9ee03c5a0406"),
    f"{MODELS}/rec.onnx": ("rec.onnx", "4f153794605e0f8de6bf1965fee8a4a83abd04154215b9ce27f8ad28e3c68f48"),
    f"{MODELS}/dict.txt": ("dict.txt", "c5cbe34ef40c29c4df07ed012bf96569cb69a2d2a01a07027e9f13cb832bd9cd"),
    f"{MODELS}/README.md": ("README.md", "f81d686bb03efdaaeb98c0808dca5b402c3b89c7b6d133003e4d347fcb6d7327"),
    "LICENSE": ("LICENSE-Apache-2.0.txt", "62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a"),
}
# files of earlier model sets that must not stay beside these
GONE = ["README-det.md", "README-rec.md"]
NOTICE = """Text recognition models served with Candelabra (candelabra.eu)

det.onnx  PP-OCRv6_tiny_det  (PaddlePaddle, text detection)
rec.onnx  PP-OCRv6_tiny_rec  (PaddlePaddle, text recognition)
dict.txt  the recognition dictionary of PP-OCRv6_tiny_rec (character_dict of
          its inference.yml, one character per line)

Copyright PaddlePaddle Authors. Licensed under the Apache License, Version 2.0
(LICENSE-Apache-2.0.txt). Source: PaddleOCR, https://github.com/PaddlePaddle/PaddleOCR.
Converted to ONNX with paddle2onnx (opset 17) by pdf2typst,
https://github.com/holg/pdf2typst ({models}, README.md); the same files as
pdf2typst ships.
""".format(models=MODELS)


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def main():
    src = None
    if "--from" in sys.argv:
        src = sys.argv[sys.argv.index("--from") + 1]
    elif os.path.isdir(os.path.join(SIBLING, MODELS)):
        src = SIBLING
    os.makedirs(OUT, exist_ok=True)
    stale = []
    for path, (local, want) in FILES.items():
        dest = os.path.join(OUT, local)
        if src is not None:
            mine = os.path.join(src, path)
            print("copying", mine)
            shutil.copyfile(mine, dest)
            got = sha256(dest)
            if got != want:
                stale.append((local, got))
        else:
            url = RAW.format(pin=PIN, path=path)
            print("fetching", url)
            with urllib.request.urlopen(url) as r, open(dest + ".part", "wb") as f:
                f.write(r.read())
            got = sha256(dest + ".part")
            if got != want:
                os.remove(dest + ".part")
                sys.exit(f"{local}: SHA-256 {got}, expected {want}")
            os.replace(dest + ".part", dest)
    for name in GONE:
        p = os.path.join(OUT, name)
        if os.path.exists(p):
            os.remove(p)
    with open(os.path.join(OUT, "NOTICE.txt"), "w") as f:
        f.write(NOTICE)
    lines = sum(1 for _ in open(os.path.join(OUT, "dict.txt"), encoding="utf-8"))
    size = sum(os.path.getsize(os.path.join(OUT, n)) for n in os.listdir(OUT))
    print(f"{lines} dictionary entries, {size / 1e6:.1f} MB written to {OUT}")
    if stale:
        print("\nThese files differ from PIN (pdf2typst changed them): after pushing")
        print("pdf2typst, set PIN to its commit and SUMS in FILES to:")
        for local, got in stale:
            print(f"  {local}: {got}")


if __name__ == "__main__":
    main()

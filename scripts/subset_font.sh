#!/usr/bin/env bash
# Cuts the Chinese signs that the game uses out of WenQuanYi Micro Hei, as it is published by
# Debian. Run it after new Chinese words. Needs uv; the download is kept in target/font-source.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

uv run --no-project --with 'fonttools==4.61.1' python3 - "$ROOT" <<'PY'
import hashlib
import io
from pathlib import Path
import sys
import tarfile
import urllib.request

from fontTools import subset
from fontTools.ttLib import TTFont

URL = "https://deb.debian.org/debian/pool/main/f/fonts-wqy-microhei/fonts-wqy-microhei_0.2.0-beta.orig.tar.gz"
SHA256 = "2802ac8023aa36a66ea6e7445854e3a078d377ffff42169341bd237871f7213e"
# Latin letters and the punctuation of both languages.
ALWAYS = [(0x20, 0x7E), (0xA0, 0xFF), (0x2000, 0x206F), (0x3000, 0x303F), (0xFF00, 0xFFEF)]

root = Path(sys.argv[1])
archive = root / "target/font-source/wqy-microhei-0.2.0-beta.tar.gz"
if not archive.exists():
    archive.parent.mkdir(parents=True, exist_ok=True)
    archive.write_bytes(urllib.request.urlopen(URL, timeout=60).read())
data = archive.read_bytes()
if hashlib.sha256(data).hexdigest() != SHA256:
    raise SystemExit(f"{archive} is not the published archive")
with tarfile.open(fileobj=io.BytesIO(data)) as source:
    collection = source.extractfile("wqy-microhei/wqy-microhei.ttc").read()

font = TTFont(io.BytesIO(collection), fontNumber=0, recalcTimestamp=False)
known = font.getBestCmap()
used = {ord(c) for path in (root / "src").rglob("*.rs") for c in path.read_text(encoding="utf-8")}
missing = sorted(chr(code) for code in used - known.keys() if 0x3400 <= code <= 0x9FFF)
if missing:
    raise SystemExit(f"the font lacks {''.join(missing)}")
wanted = used | {code for first, last in ALWAYS for code in range(first, last + 1)}

options = subset.Options(layout_features=["*"], name_IDs=["*"], name_languages=["*"], name_legacy=True)
options.notdef_outline = True
options.recalc_timestamp = False
options.harfbuzz_repacker = False
subsetter = subset.Subsetter(options=options)
subsetter.populate(unicodes=wanted & known.keys())
subsetter.subset(font)
output = root / "assets/fonts/wqy-microhei-ui.ttf"
font.save(output)
print(f"{output.relative_to(root)}: {len(font.getBestCmap())} signs, {output.stat().st_size} bytes")
PY

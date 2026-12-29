"""Downloads the raw material that sources.csv names.

    python fetch.py <raw folder>

Recordings come from the FSD50K collection (single files of Freesound), packs from a public mirror of OpenGameArt, music from
the composer's own site, the voice model from its release page. What is there already is left alone.
"""
import csv
import io
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).parent
HUB = "https://huggingface.co/datasets/"
VOICES = "https://github.com/thewh1teagle/kokoro-onnx/releases/download/"
KOKORO = {
    "kokoro-v1.0.onnx": VOICES + "model-files-v1.0/kokoro-v1.0.onnx",
    "voices-v1.0.bin": VOICES + "model-files-v1.0/voices-v1.0.bin",
    "kokoro-v1.1-zh.onnx": VOICES + "model-files-v1.1/kokoro-v1.1-zh.onnx",
    "voices-v1.1-zh.bin": VOICES + "model-files-v1.1/voices-v1.1-zh.bin",
    "config-v1.1-zh.json": "https://huggingface.co/hexgrad/Kokoro-82M-v1.1-zh/resolve/main/config.json",
}


def ask(url, first=None, last=None):
    head = {"User-Agent": "asset-fetch/1.0"}
    if first is not None:
        head["Range"] = f"bytes={first}-{last}"
    for wait in (5, 20, 60, None):
        try:
            return urllib.request.urlopen(urllib.request.Request(url, headers=head), timeout=120)
        except OSError:
            if wait is None:
                raise
            time.sleep(wait)


def download(url, to):
    if to.exists():
        return
    to.parent.mkdir(parents=True, exist_ok=True)
    part = to.with_suffix(".part")
    with ask(url) as answer, open(part, "wb") as f:
        shutil.copyfileobj(answer, f)
    part.rename(to)
    print(to, flush=True)


class Remote(io.RawIOBase):
    """A file on a server of which only the parts that are read are sent."""

    def __init__(self, url):
        with ask(url, 0, 0) as answer:
            self.url, self.size, self.at = answer.url, int(answer.headers["Content-Range"].split("/")[1]), 0

    def seekable(self):
        return True

    def readable(self):
        return True

    def tell(self):
        return self.at

    def seek(self, to, whence=0):
        self.at = {0: 0, 1: self.at, 2: self.size}[whence] + to
        return self.at

    def readinto(self, buffer):
        n = min(len(buffer), self.size - self.at)
        if n <= 0:
            return 0
        with ask(self.url, self.at, self.at + n - 1) as answer:
            data = answer.read()
        buffer[:len(data)] = data
        self.at += len(data)
        return len(data)


def unpack(raw, pack, place, wanted):
    """One upload of a pack out of the mirror: `place` is the archive of the mirror and the file in it."""
    folder = raw / "packs" / pack
    if all((folder / name).exists() for name in wanted):
        return
    archive, member = place.split("#", 1)
    with zipfile.ZipFile(io.BufferedReader(Remote(f"{HUB}nyuuzyou/OpenGameArt-CC0/resolve/main/{archive}"), 1 << 20)) as z:
        data = z.read(member)
    with tempfile.TemporaryDirectory() as t:
        file = Path(t) / "upload" / Path(member).name
        file.parent.mkdir()
        file.write_bytes(data)
        if file.suffix in (".zip", ".7z"):
            subprocess.run(["7z", "x", "-y", "-bso0", "-bsp0", f"-o{t}/out", str(file)], check=True)
        found = {f.name: f for f in Path(t).rglob("*") if f.is_file()}
        folder.mkdir(parents=True, exist_ok=True)
        for name in wanted:
            shutil.copyfile(found[name], folder / name)
            print(folder / name, flush=True)


def main():
    raw = Path(sys.argv[1])
    with open(HERE / "sources.csv", newline="") as f:
        rows = list(csv.DictReader(f))
    jobs = [(row["get"], raw / row["file"]) for row in rows if not row["file"].startswith("packs/")]
    jobs += [(url, raw / "kokoro" / name) for name, url in KOKORO.items()]
    with ThreadPoolExecutor(6) as pool:
        list(pool.map(lambda job: download(*job), jobs))
    packs = {}
    for row in rows:
        if row["file"].startswith("packs/"):
            _, pack, name = row["file"].split("/", 2)
            packs.setdefault((pack, row["get"]), []).append(name)
    for (pack, place), names in packs.items():
        unpack(raw, pack, place, names)


if __name__ == "__main__":
    main()

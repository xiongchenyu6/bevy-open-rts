"""Measures every shipped file and names those that miss their target.

    python check.py <assets folder> [--table]

Loudness is what ffmpeg's ebur128 says: the loudest 400 ms, for music the whole piece. A loop is heard over its own seam.
"""
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
import soundfile as sf

SIGNS = {"power_down", "power_up", "crate", "sold", "captured", "siren", "select", "order", "attack", "rally", "training", "ready", "promoted", "alert",
         "power_ready", "start", "message"}


def target(path):
    """Kind, loudness, how far from it, longest start silence in ms."""
    if "music" in path.parts:
        return "music", -18.0, 0.5, 300  # a piece may swell
    if "voice" in path.parts:
        return "voice", -17.0, 1.0, 40
    name = re.sub(r"_\d$", "", path.stem)
    if name.endswith("_loop"):
        return "loop", -20.0, 1.0, 1e9
    if name.startswith("ui_") or name in SIGNS:
        return "interface", -20.0, 1.0, 4
    return "world", -14.0, 1.0, 4


def loudness(path, kind):
    pad = "" if kind == "music" else "adelay=400:all=1,apad=pad_dur=0.5,"
    repeat = ["-stream_loop", "2"] if kind == "loop" else []
    text = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", *repeat, "-i", str(path), "-af", f"{pad}ebur128=framelog=verbose:metadata=1,ametadata=print:key=lavfi.r128.M:file=-",
                           "-f", "null", "-"], capture_output=True, text=True, check=True)
    if kind == "music":
        return float(re.findall(r"I:\s+(-?[\d.]+) LUFS", text.stderr)[-1])
    return max(float(v) for v in re.findall(r"lavfi\.r128\.M=(-?[\d.]+)", text.stdout))


def seam(m, rate):
    """The bend over the seam against the bends elsewhere: 1 is like everywhere. What is below -60 dBFS nobody hears."""
    row = np.concatenate([m[-rate // 10:], m[:rate // 10]])
    step = np.abs(np.diff(row, 2))
    k = rate // 10 - 1
    usual = np.sort(np.abs(np.diff(m, 2)))[int(len(m) * 0.995)]
    return float(step[k - 2:k + 3].max() / max(usual, 1e-3))


def measure(path):
    kind, lufs, slack, late = target(path)
    x, rate = sf.read(str(path), always_2d=True)
    size = np.abs(x).max(axis=1)
    m = x.mean(axis=1)
    row = {
        "file": str(path), "kind": kind, "seconds": len(x) / rate, "lufs": loudness(path, kind), "peak": 20 * np.log10(size.max()),
        "start": 1000 * int(np.argmax(size > size.max() * 0.03)) / rate, "dc": abs(m.mean()), "seam": seam(m, rate) if kind == "loop" else 0.0,
        "kb": path.stat().st_size / 1000, "channels": x.shape[1], "rate": rate,
    }
    row["wrong"] = [what for what, is_wrong in {
        "loudness": abs(row["lufs"] - lufs) > slack, "peak": row["peak"] > -0.95, "start": row["start"] > late, "dc": row["dc"] > 0.002,
        "seam": row["seam"] > 3.0, "end": kind != "loop" and size[-rate // 100:].max() > 0.02 * size.max()}.items() if is_wrong]
    return row


def main():
    folder = Path(sys.argv[1])
    files = sorted(f for f in folder.rglob("*") if f.suffix in (".wav", ".ogg"))
    with ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(measure, files))
    if "--table" in sys.argv:
        for r in rows:
            print(f"{Path(r['file']).relative_to(folder)!s:<52}{r['seconds']:7.2f}s {r['lufs']:6.1f} LUFS {r['peak']:6.1f} dBFS  start {r['start']:5.1f} ms"
                  f"  seam {r['seam']:4.1f} {r['kb']:7.0f} kB  {' '.join(r['wrong'])}")
    for kind in ("world", "loop", "interface", "voice", "music"):
        k = [r for r in rows if r["kind"] == kind]
        if k:
            print(f"{kind:<10}{len(k):4} files {sum(r['kb'] for r in k) / 1000:6.2f} MB  {min(r['seconds'] for r in k):.2f}-{max(r['seconds'] for r in k):.2f} s"
                  f"  {min(r['lufs'] for r in k):.1f} to {max(r['lufs'] for r in k):.1f} LUFS  peak {max(r['peak'] for r in k):.1f} dBFS")
    wrong = [r for r in rows if r["wrong"]]
    for r in wrong:
        print("WRONG", r["file"], " ".join(r["wrong"]), f"{r['lufs']:.1f} LUFS, peak {r['peak']:.1f}, start {r['start']:.1f} ms, seam {r['seam']:.1f}")
    print(f"{len(rows)} files, {len(wrong)} wrong")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()

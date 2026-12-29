"""Pictures and numbers of sounds, for somebody who cannot hear them.

    python look.py sheet.jpg [--span 2.0] [--columns 6] [--loops] files or folders...

Every tile: wave above, spectrogram below (40 Hz to 16 kHz, a line at 100 Hz, 1 kHz and 10 kHz, 80 dB deep, one tick per 0.1 s).
The table on standard output: length, loudest 400 ms, peak, start, time to -20 and -40 dB, share of the energy in five bands,
centre of the spectrum, level of the last 30 ms, for loops how much the seam stands out (1 = like any other place), and how
much loudness is lost on small speakers (nothing below 200 Hz).
"""
import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).parent))
import dsp
from dsp import RATE

COLOURS = np.array([[0, 0, 4], [28, 16, 68], [79, 18, 123], [129, 37, 129], [181, 54, 122], [229, 80, 100], [251, 135, 97], [254, 194, 135], [252, 253, 191]], float)
ROWS, LOW, HIGH = 116, 40.0, 16000.0


def spectrogram(x, columns, span):
    """Short windows for high tones, long ones for low tones: sharp in time where it matters."""
    f_row = np.geomspace(HIGH, LOW, ROWS)
    centres = (np.arange(columns) + 0.5) * span / columns * RATE
    out = np.zeros((ROWS, columns))
    for size, lo, hi in ((256, 3000, 1e9), (1024, 400, 3000), (4096, 0, 400)):
        w = np.hanning(size)
        padded = np.concatenate([np.zeros(size), x, np.zeros(size * 2)])
        at = np.minimum(centres.astype(int) + size // 2, len(padded) - size)
        frames = padded[at[:, None] + np.arange(size)] * w
        power = np.abs(np.fft.rfft(frames, axis=1)) ** 2 / (w ** 2).sum()
        rows = np.where((f_row >= lo) & (f_row < hi))[0]
        step = np.sqrt(f_row[0] / f_row[1])
        for r in rows:
            a, b = f_row[r] / step * size / RATE, f_row[r] * step * size / RATE
            i, j = int(np.floor(a)), max(int(np.floor(a)) + 1, int(np.ceil(b)))
            out[r] = power[:, i:j].mean(axis=1)
    return 10 * np.log10(out + 1e-12)


def paint(level, deep=80.0):
    t = np.clip(level / deep + 1, 0, 1) * (len(COLOURS) - 1)
    i = np.minimum(t.astype(int), len(COLOURS) - 2)
    k = (t - i)[..., None]
    return (COLOURS[i] * (1 - k) + COLOURS[i + 1] * k).astype(np.uint8)


def fall(x, below):
    """Seconds from the peak until the envelope stays `below` decibels under it."""
    e = np.sqrt(np.convolve(x ** 2, np.ones(480) / 480, "same"))
    top = int(e.argmax())
    above = np.where(e[top:] > e[top] * dsp.db(-below))[0]
    return above[-1] / RATE if len(above) else 0.0


def seam(x, width=0.03):
    """How much the step from the end to the start stands out from all other steps of the same width."""
    n = dsp.count(width)
    y = np.concatenate([x, x[:2 * n]])
    w = np.hanning(n)
    k = (len(y) - n) // (n // 2)
    f = np.log(np.abs(np.fft.rfft(np.stack([y[i * n // 2:i * n // 2 + n] * w for i in range(k)]), axis=1)) ** 2 + 1e-9)
    bands = np.stack([b.mean(axis=1) for b in np.array_split(f[:, 1:n // 3], 24, axis=1)], axis=1)
    steps = np.sqrt(((bands[2:] - bands[:-2]) ** 2).mean(axis=1))
    at = (len(x) - n) // (n // 2)
    return float(steps[max(0, at - 1):at + 2].max() / np.percentile(steps, 90))


def measure(path, x, is_loop):
    m = x if x.ndim == 1 else x.mean(axis=1)
    peak = np.abs(x).max()
    f = np.abs(np.fft.rfft(m)) ** 2
    hz = np.fft.rfftfreq(len(m), 1 / RATE)
    share = [f[(hz >= a) & (hz < b)].sum() / f.sum() for a, b in ((20, 120), (120, 500), (500, 2000), (2000, 6000), (6000, 24000))]
    centre = np.exp((np.log(np.maximum(hz[1:], 20)) * f[1:]).sum() / f[1:].sum())
    last = np.sqrt((m[-dsp.count(0.03):] ** 2).mean()) / np.abs(m).max()
    row = dict(name=path.stem, s=len(x) / RATE, lufs=dsp.loudest(x), peak=20 * np.log10(peak + 1e-9),
               start=dsp.onset(m, -30) / RATE * 1000, t20=fall(m, 20), t40=fall(m, 40), share=share, hz=centre,
               last=20 * np.log10(last + 1e-9), dc=abs(m.mean()), crest=20 * np.log10(peak / np.sqrt((m ** 2).mean()) + 1e-9))
    row["seam"] = seam(m) if is_loop else 0.0
    row["small"] = dsp.loudest(dsp.high(x, 200, 4)) - row["lufs"]
    return row


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("sheet")
    p.add_argument("files", nargs="+")
    p.add_argument("--span", type=float, default=0.0, help="seconds per tile; 0: each sound fills its tile")
    p.add_argument("--columns", type=int, default=6)
    p.add_argument("--width", type=int, default=250)
    p.add_argument("--loops", action="store_true")
    a = p.parse_args()
    files = []
    for f in map(Path, a.files):
        files += sorted(q for q in f.rglob("*") if q.suffix in (".wav", ".ogg", ".flac", ".mp3")) if f.is_dir() else [f]
    wave, gap, text = 34, 6, 24
    high = text + wave + ROWS + gap
    rows = -(-len(files) // a.columns)
    sheet = Image.new("RGB", (a.columns * (a.width + gap), rows * high), (18, 18, 20))
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default(10)
    print(f"{'name':<26}{'s':>6}{'LUFS':>7}{'peak':>6}{'crest':>6}{'start':>6}{'t20':>6}{'t40':>6}  low/mid-low/mid/high/air %   {'Hz':>6}{'last':>6}{'seam':>6}{'small':>6}")
    for i, f in enumerate(files):
        try:
            x = dsp.load(f, stereo=True)
        except Exception as e:
            print(f.name, "unreadable", repr(e)[:80])
            continue
        if np.allclose(x[:, 0], x[:, 1]):
            x = x[:, 0]
        r = measure(f, x, a.loops or "loop" in f.stem)
        bands = "/".join(f"{100 * s:3.0f}" for s in r["share"])
        print(f"{r['name'][-26:]:<26}{r['s']:6.2f}{r['lufs']:7.1f}{r['peak']:6.1f}{r['crest']:6.1f}{r['start']:6.1f}{r['t20']:6.2f}{r['t40']:6.2f}  {bands}   {r['hz']:6.0f}{r['last']:6.0f}{r['seam']:6.2f}{r['small']:6.1f}{'  DC ' + format(r['dc'], '.4f') if r['dc'] > 0.002 else ''}")
        m = x if x.ndim == 1 else x.mean(axis=1)
        span = a.span or len(m) / RATE
        ox, oy = (i % a.columns) * (a.width + gap), (i // a.columns) * high
        draw.text((ox + 2, oy), r["name"][-38:], fill=(235, 235, 235), font=font)
        draw.text((ox + 2, oy + 11), f"{r['s']:.2f}s {r['lufs']:.1f}LUFS {r['peak']:.1f}dB {r['hz']:.0f}Hz", fill=(150, 170, 190), font=font)
        box = oy + text
        per = max(1, int(span * RATE / a.width))
        for c in range(a.width):
            s = m[c * per:(c + 1) * per]
            if len(s):
                draw.line((ox + c, box + wave / 2 - s.max() * wave / 2, ox + c, box + wave / 2 - s.min() * wave / 2), fill=(120, 200, 160))
        g = spectrogram(m, a.width, span)
        sheet.paste(Image.fromarray(paint(g - g.max())), (ox, box + wave))
        for hz in (100, 1000, 10000):
            y = box + wave + ROWS * np.log(HIGH / hz) / np.log(HIGH / LOW)
            draw.line((ox, y, ox + 5, y), fill=(255, 255, 255))
        for k in range(1, int(span / 0.1) + 1 if span < 6 else 0):
            tx = ox + a.width * k * 0.1 / span
            draw.line((tx, box + wave + ROWS - (6 if k % 10 == 0 else 3), tx, box + wave + ROWS), fill=(255, 255, 255))
    if a.sheet.lower() != "none":
        sheet.save(a.sheet, quality=80)


if __name__ == "__main__":
    main()

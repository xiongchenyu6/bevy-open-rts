"""The music: passages of Scott Buckley's orchestral pieces (CC-BY 4.0), cut at the bar and brought to one loudness.

    python music.py <raw folder> <assets/music> [name ...]

Where a passage has two parts, the piece jumps from a place to a later one that sounds the same, so that it keeps its own ending.
"""
import sys
from pathlib import Path

import numpy as np

import dsp
from dsp import RATE, count

# name: piece, its parts (from, to), seconds of the change between the parts, of fading in, of fading out
PASSAGES = {
    "menu": ("juggernaut", [(1.15, 80.64), (157.44, 222.0)], 0.04, 0.02, 1.0),
    "calm_1": ("machina", [(1.10, 95.90), (278.03, 290.9)], 1.0, 0.02, 1.0),
    "calm_2": ("intervention", [(2.04, 70.40), (221.60, 256.0)], 0.5, 0.005, 2.0),
    "battle_1": ("goliath", [(47.08, 117.20), (351.71, 361.7)], 0.1, 0.005, 1.8),
    "battle_2": ("red", [(97.88, 132.46), (155.50, 206.0)], 0.03, 0.005, 3.0),
    "victory": ("the-fall", [(365.37, 380.0)], 0.0, 0.005, 1.0),
    "defeat": ("the-fall", [(1.09, 12.4)], 0.0, 0.005, 3.0),
}
LUFS = -18.0


SLACK = 0.012


def ramp(seconds):
    return (np.sin(np.linspace(0, np.pi / 2, count(seconds))) ** 2)[:, None]


def join(x, part, change):
    """Goes over from the end of `x` to `part` within `change` seconds. `part` begins 12 ms early and is moved by up to twice that,
    to where the deep tones of both swing together, so that they do not cancel each other."""
    n = count(change)
    a, b = (dsp.low(y.mean(axis=1), 500) for y in (x[-n:], part))
    like = [np.dot(a, b[k:k + n]) / (np.linalg.norm(a) * np.linalg.norm(b[k:k + n]) + 1e-9) for k in range(0, count(2 * SLACK), 8)]
    part = part[8 * int(np.argmax(like)):]
    c = np.clip(max(like), 0, 1)
    up = ramp(change)
    up, down = (c * w + (1 - c) * np.sqrt(w) for w in (up, up[::-1]))
    return np.concatenate([x[:-n], x[-n:] * down + part[:n] * up, part[n:]])


def passage(raw, piece, parts, change, into, out):
    file = raw / "music" / f"{piece}.mp3"
    x = dsp.load(file, *parts[0], stereo=True)
    for start, end in parts[1:]:
        x = join(x, dsp.load(file, start - change - SLACK, end, stereo=True), change)
    x = dsp.high(x, 28.0)
    x[:count(into)] *= ramp(into)
    x[-count(out):] *= ramp(out)[::-1]
    return x


def main():
    raw, folder, only = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:]
    for name, cut in PASSAGES.items():
        if only and name not in only:
            continue
        x = dsp.level(passage(raw, *cut), LUFS, -1.5, dsp.integrated, 2.0)
        dsp.save(folder / f"{name}.ogg", x, 2.5)
        print(name, f"{len(x) / RATE:.1f}s {dsp.integrated(x):.1f} LUFS", flush=True)


if __name__ == "__main__":
    main()

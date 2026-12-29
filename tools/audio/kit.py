"""What the group scripts share: raw recordings by name, a list of the sounds a script makes, the way they are finished.

A group script is called with the folder of raw recordings, the folder to write to and, if wanted, the names to make:
    python weapons.py raw assets/sfx shell bullet
"""
import sys
from pathlib import Path

import numpy as np
from scipy import signal

import dsp
from dsp import (RATE, band, count, crackle, curve, db, dice, drift, drive, ends, fit, from_onset, high, low, noise, phase, shape, speed, sweep_low,
                 unit)

RAW = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("raw")
MADE = {}
# Loudest 400 ms of every kind (LUFS), so that the game can mix with one gain per kind.
LOUD = {"world": -14.0, "loop": -20.0, "sign": -20.0}


def clip(number, start=0.0, end=None, speed=1.0, stereo=False):
    """A recording from Freesound."""
    return dsp.load(RAW / "freesound" / f"{number}.wav", start, end, speed, stereo)


def pack(path, start=0.0, end=None, speed=1.0, stereo=False):
    """A file of a pack from OpenGameArt."""
    return dsp.load(RAW / "packs" / path, start, end, speed, stereo)


def hits(x, apart=0.08, below=-14.0):
    """Start times of the separate bangs in a recording."""
    e = dsp.follow(x, 0.0004, 0.02)
    lag = count(0.004)
    rise = e - np.concatenate([np.zeros(lag), e[:-lag]])
    at, _ = signal.find_peaks(np.concatenate([[0], rise]), height=rise.max() * db(below), distance=count(apart))
    return np.maximum(0, at - lag) / RATE


def bang(x, number=0, seconds=1.0, apart=0.08, below=-14.0):
    """One bang out of a recording of several, from its first moment on."""
    at = count(hits(x, apart, below)[number])
    near = x[max(0, at - count(0.004)):at + count(seconds)]
    return dsp.ends(dsp.from_onset(near, -22.0), 0.0002, 0.03)


def snap(x, gain=5.0, seconds=0.004):
    """Lifts the first moment of a sound."""
    t = np.arange(len(x)) / RATE
    return x * (1 + (db(gain) - 1) * np.exp(-t / seconds))


def turned(x, by):
    """Starts a loop at another place."""
    return np.roll(x, count(by), axis=0)


# --- materials that several groups use ------------------------------------------------------------

def rain(pieces, seconds, seed, many, start=0.0, falling=2.2, low_speed=0.7, high_speed=1.5):
    """Many small recordings that come down one after the other: dense at first, then fewer."""
    r = dice(seed)
    out = np.zeros(count(seconds + 1.5))
    at = start + (seconds - start) * r.random(many) ** falling
    for moment in at:
        x = unit(speed(pieces[r.integers(len(pieces))], r.uniform(low_speed, high_speed)))
        k = count(moment)
        n = min(len(x), len(out) - k)
        out[k:k + n] += x[:n] * r.uniform(0.15, 1.0) * np.exp(-1.2 * moment / seconds)
    return fit(out, seconds)


def bits(name, numbers, seconds=0.6):
    """Pieces of a pack, each from its first moment on."""
    return [ends(fit(from_onset(pack(name % k), -24), seconds), 0.0003, 0.1) for k in numbers]


STONE = "75-cc0-breaking-falling-hit-sfx/bfh1_rock_%s_%02d.ogg"
METAL = "75-cc0-breaking-falling-hit-sfx/bfh1_metal_%s_%02d.ogg"


def stones(seconds=0.6):
    return bits(STONE.replace("%s", "falling"), (1, 2, 3, 4), seconds) + bits(STONE.replace("%s", "breaking"), (1, 2), seconds)


def scraps(seconds=0.7):
    return bits(METAL.replace("%s", "falling"), (1, 2, 3, 4, 5), seconds) + bits(METAL.replace("%s", "hit"), (1, 3, 5), seconds)


def hiss(seconds, seed, hz=2600):
    """Air is let out of a cylinder."""
    x = high(noise(seconds, seed, 1.0), hz * 0.6) * (1 + 0.3 * drift(seconds, seed + 1, 60))
    return shape(sweep_low(x, curve([(0, hz * 4), (seconds, hz)], seconds)), [(0, -20), (0.015, 0), (0.3 * seconds, -6), (seconds, -60)])


def servo(seconds, start, end, seed, teeth=11):
    """An electric drive that turns: its pitch follows the speed."""
    f = curve([(0, start * 0.5), (0.12 * seconds, start), (0.85 * seconds, end), (seconds, end * 0.5)], seconds)
    f = f * (1 + 0.01 * drift(seconds, seed, 30))
    x = np.tanh(2.2 * np.sin(phase(f)) + 1.1 * np.sin(phase(f * teeth / 4) + 0.7 * np.sin(phase(f))))
    x += 0.35 * band(noise(seconds, seed + 1), 900, 5000) * (0.6 + 0.4 * np.sin(phase(f * 0.5)))
    return shape(band(x, 160, 5200), [(0, -30), (0.05, 0), (0.9 * seconds, -2), (seconds, -40)])


def note(hz, seconds, half=0.12, bright=1.0):
    """A struck reed behind a panel: soft partials that die at different speeds. `half` is the time to -20 dB."""
    t = np.arange(count(seconds)) / RATE
    x = np.zeros(len(t))
    for k, f in enumerate(np.atleast_1d(hz)):
        for i, (ratio, gain) in enumerate([(1, 0), (2.003, -9), (3.01, -15), (4.98, -24), (0.5, -10)]):
            x += db(gain * bright - 3 * k) * np.sin(2 * np.pi * f * ratio * t + 0.8 * np.exp(-t / 0.02) * np.sin(2 * np.pi * f * 2 * t)) * 10 ** (-t / (half / (1 + 0.45 * i)))
    knock = band(noise(0.006, int(np.atleast_1d(hz)[0])), 900, 5000)
    x[:len(knock)] += shape(knock, [(0, 0), (0.006, -40)]) * 0.35
    x *= np.minimum(1, t / 0.0015)
    return ends(low(drive(unit(x), 3), 5200), 0.0003, min(0.03, seconds / 4))


def arc_weld(seconds, seed, on):
    """Welding: the arc rattles with the current and spits."""
    t = np.arange(count(seconds)) / RATE
    beat = np.abs(np.sin(2 * np.pi * 50 * t)) ** 3
    x = band(noise(seconds, seed, 0.5), 700, 9000) * (0.25 + 0.75 * beat) * (0.6 + 0.4 * drift(seconds, seed + 1, 35))
    x += 0.9 * high(crackle(seconds, seed + 2, 170, (-20, 0)), 900)
    gate = np.zeros(len(t))
    for a, b in on:
        gate[count(a):count(b)] = 1
    k = np.ones(count(0.004)) / count(0.004)
    return x * np.convolve(gate, k, "same")


# --- making and finishing -------------------------------------------------------------------------

def sound(file, takes=1, kind="world", ending="wav", quality=3.0):
    """Marks a function that makes one sound; with several takes it is given the number of the take."""
    def keep(make):
        MADE[file] = (make, takes, kind, ending, quality)
        return make
    return keep


def finish(x, kind):
    if kind == "loop":
        return dsp.endless(x, lambda row: dsp.level(dsp.high(row, 24.0), LOUD[kind], -2.0))
    x = dsp.from_onset(dsp.high(x, 24.0), -36.0, 0.0008)
    x = dsp.ends(x, 0.0005, min(0.08, len(x) / RATE / 4))
    return dsp.level(x, LOUD[kind], -1.7)


def main():
    out, only = Path(sys.argv[2]), sys.argv[3:]
    for file, (make, takes, kind, ending, quality) in MADE.items():
        if only and file not in only:
            continue
        for take in range(takes):
            x = finish(make(take) if takes > 1 else make(), kind)
            name = f"{file}_{take + 1}.{ending}" if takes > 1 else f"{file}.{ending}"
            dsp.save(out / name, x, quality, kind == "loop")
            print(name, f"{len(x) / RATE:.2f}s", f"{dsp.loudest(x):.1f} LUFS", flush=True)

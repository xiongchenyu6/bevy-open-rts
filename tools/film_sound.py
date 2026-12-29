#!/usr/bin/env python3
"""Gives the films of `shot` their sound: film_sound.py <assets> <directory with sounds.txt>

`sounds.txt` tells what the game played and when. The films get a sound track, and for each one the loudness and the peak of the whole mix are printed."""
import subprocess
import sys
from pathlib import Path

import numpy as np

RATE = 44100


def decoded(path):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "f32le", "-ac", "1", "-ar", str(RATE), "-"], stdout=subprocess.PIPE, check=True).stdout
    return np.frombuffer(raw, np.float32)


def sides(gain, side):
    """Loudness left and right, the way Bevy's two ears hear something in front of the listener."""
    return gain * 0.75 * (1 - 0.33 * side), gain * 0.75 * (1 + 0.33 * side)


def main():
    assets, folder = Path(sys.argv[1]), Path(sys.argv[2])
    events = [line.split() for line in (folder / "sounds.txt").read_text().splitlines()]
    files = {}
    films = [(float(e[1]), e[2]) for e in events if e[0] == "film"]
    end = max(float(e[1]) for e in events) + 4
    mix = np.zeros((int(end * RATE) + RATE, 2), np.float32)

    def file(name):
        if name not in files:
            files[name] = decoded(assets / name)
        return files[name]

    loops = {}
    for what, time, name, *rest in events:
        at = int(float(time) * RATE)
        if what == "start":
            gain, side, speed = map(float, rest)
            sound = file(name)
            sound = np.interp(np.arange(0, len(sound), speed), np.arange(len(sound)), sound)[: len(mix) - at]
            for ear, level in enumerate(sides(gain, side)):
                mix[at : at + len(sound), ear] += sound * level
        elif what in ("begin", "level"):
            loops.setdefault(name, []).append((at, what, *map(float, rest)))
    for name, steps in loops.items():
        sound, begun, level = file(name), 0, (0.0, 0.0)
        for (at, what, *rest), (until, *_) in zip(steps, steps[1:] + [(steps[-1][0], "")]):
            if what == "begin":
                begun, level = at, (0.0, 0.0)
                continue
            place = np.arange(at - begun, until - begun)
            goal = sides(*rest) if not name.startswith("music") else (rest[0], rest[0])
            piece = sound[place % len(sound)] if not name.startswith("music") else np.where(place < len(sound), sound[np.minimum(place, len(sound) - 1)], 0)
            ramp = np.linspace(0, 1, len(place), endpoint=False)
            for ear in range(2):
                mix[at:until, ear] += piece * (level[ear] + (goal[ear] - level[ear]) * ramp)
            level = goal
    for time, name in films:
        film = folder / name
        seconds = float(subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", film], stdout=subprocess.PIPE, check=True).stdout)
        part = mix[int(time * RATE) :][: int(seconds * RATE)]
        loud = 20 * np.log10(max(np.sqrt(np.mean(part**2)), 1e-9))
        peak = 20 * np.log10(max(np.abs(part).max(), 1e-9))
        whole = film.with_suffix(".sound.mp4")
        command = ["ffmpeg", "-v", "error", "-y", "-i", film, "-f", "f32le", "-ac", "2", "-ar", str(RATE), "-i", "-", "-c:v", "copy", "-c:a", "aac", "-b:a", "160k", "-shortest", whole]
        subprocess.run(command, input=np.clip(part, -1, 1).tobytes(), check=True)
        whole.replace(film)
        print(f"{name}: {seconds:.1f} s, {loud:.1f} dB rms, peak {peak:.1f} dB, over the limit {np.mean(np.abs(part) > 1) * 100:.3f} %")


main()

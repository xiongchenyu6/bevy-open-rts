"""Places and weather: wide, quiet, without anything that is noticed twice."""
import numpy as np

from dsp import band, count, crackle, db, drift, drive, fit, from_onset, high, layers, loop, low, noise, RATE, shape
from kit import clip, main, sound


def rows(number, seconds, starts, piece, speed=1.0, fade=1.6):
    """A long bed out of a shorter recording: pieces from different places run into each other."""
    out = np.zeros((count(seconds), 2))
    k = np.arange(count(piece)) / RATE
    window = np.minimum(1, np.minimum(k / fade, (piece - k) / fade)).clip(0) ** 0.5
    step = piece - fade
    for i in range(int(np.ceil(seconds / step)) + 1):
        for side in (0, 1):
            at = starts[(i * 2 + side) % len(starts)]
            x = fit(clip(number, at, at + piece * speed, speed), piece) * window
            from_ = count(i * step)
            n = min(len(x), len(out) - from_)
            if n > 0:
                out[from_:from_ + n, side] += x[:n]
    return out


def gusts(seconds, seed, slope, bands, per_second=0.35, depth=12.0):
    """Wind out of noise: every band swells on its own, left and right not quite together."""
    out = np.zeros((count(seconds), 2))
    for i, (a, b, gain) in enumerate(bands):
        both = drift(seconds, seed + i, per_second)
        for side in (0, 1):
            own = drift(seconds, seed + 40 + 7 * i + side, per_second * 1.7)
            swell = db(gain + depth * (0.65 * both + 0.35 * own))
            out[:, side] += band(noise(seconds, seed + 80 + 9 * i + side, slope), a, b) * swell
    return out


SECONDS = 18.0
LONG = SECONDS + 4.0


def bed(*parts):
    return loop(layers(*parts, seconds=LONG), SECONDS, 3.0, 0.3)


@sound("desert_loop", kind="loop", ending="ogg", quality=2.0)
def desert():
    """Dry wind over dunes, sand that runs."""
    wind = rows(380941, LONG, [0.5, 8.0, 4.0, 12.5], 7.0, 0.7)
    dune = rows(424740, LONG, [9.0, 2.0, 5.5, 11.0], 6.5, 0.85)
    sand = gusts(LONG, 1100, 0.0, [(2600, 9000, -6)], 0.5, 9) * (1 + 0.5 * drift(LONG, 1101, 24))[:, None]
    air = gusts(LONG, 1110, 2.5, [(110, 420, 0), (380, 900, -7)], 0.3, 10)
    return bed((low(wind, 1400), 0), (low(high(dune, 90), 1800), -3), (air, -9), (sand, -23))


@sound("meadow_loop", kind="loop", ending="ogg", quality=2.0)
def meadow():
    """Wind in grass on high ground, insects far off."""
    grass = rows(424740, LONG, [1.0, 8.0, 4.5, 10.5], 6.5)
    leaves = rows(371719, LONG, [0.5, 6.0, 3.0, 7.4], 6.0)
    insects = rows(397679, LONG, [0.5, 6.0, 3.0, 7.5], 6.0)
    return bed((high(grass, 130), 0), (high(leaves, 300), -9), (high(insects, 3000), -27))


@sound("snow_loop", kind="loop", ending="ogg", quality=2.0)
def snow():
    """Thin cold wind that whistles over ice."""
    cold = rows(424740, LONG, [3.0, 10.0, 6.5, 0.5], 6.5, 0.78)
    whistle = rows(407029, LONG, [0.1, 3.2, 1.6, 3.8], 5.5)
    howl = rows(113173, LONG, [0.2, 4.2, 2.0, 4.8], 6.0)
    ice = gusts(LONG, 1130, 0.0, [(3500, 11000, -4)], 0.4, 8) * (1 + 0.6 * drift(LONG, 1131, 30))[:, None]
    air = gusts(LONG, 1140, 2.0, [(260, 900, 0), (900, 2400, -8)], 0.28, 10)
    return bed((high(cold, 150), 0), (whistle, -17), (howl, -17), (air, -8), (ice, -25))


@sound("ash_loop", kind="loop", ending="ogg", quality=2.0)
def ash():
    """Burnt land: the ground mutters, embers snap, hot wind."""
    deep = rows(387924, LONG, [2.0, 9.0, 5.0, 12.0], 6.5)
    air = gusts(LONG, 1150, 3.0, [(60, 260, 0), (300, 900, -8)], 0.25, 9)
    embers = np.stack([band(crackle(LONG, 1160 + s, 3.2, (-34, 0), 0.0011), 500, 7000) for s in (0, 1)], axis=1)
    far = rows(234737, LONG, [9.0, 11.5, 10.2, 12.4], 6.0)
    return bed((low(high(deep, 70), 1400), 0), (air, -3), (embers, -6), (low(far, 260), -10))


@sound("storm_loop", kind="loop", ending="ogg", quality=2.0)
def storm():
    """The storm is here: hard gusts, a howl, grains that beat on metal."""
    body = rows(424740, LONG, [10.0, 3.0, 6.5, 0.5], 6.5, 1.15)
    bushes = rows(380941, LONG, [11.0, 1.0, 6.0, 9.0], 7.0)
    rough = rows(382591, LONG, [1.0, 6.0, 3.5, 8.0], 6.5)
    howl = rows(407025, LONG, [0.2, 4.0, 2.0, 4.8], 5.5)
    grains = gusts(LONG, 1180, 0.0, [(3000, 10000, 0)], 1.1, 9) * (1 + 0.7 * drift(LONG, 1181, 45))[:, None]
    push = db(5 * drift(LONG, 1175, 0.45))[:, None]
    return bed((high(body, 60) * push, 0), (high(bushes, 150) * push, -3), (high(rough, 120), -5), (howl * push, -21), (grains, -20))


@sound("thunder", 3, ending="ogg", quality=2.0)
def thunder(take):
    n = [5.0, 5.4, 4.8][take]
    x = [clip(186907, 1.9, 1.9 + n), clip(243778, 0.3, 0.3 + n), clip(17057, 0.5, 0.5 + n)][take]
    roll = clip(242013, 0.0 + 1.2 * take, n + 1.2 * take)
    x = layers((from_onset(x, -16), 0), (low(roll, 500), -8, 0.25), seconds=n)
    return shape(drive(x, 3), [(0, 0), (1.5, 0), (3.2, -9), (n, -62)])


if __name__ == "__main__":
    main()

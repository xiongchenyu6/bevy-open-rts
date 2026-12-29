"""Engines as endless sounds, and feet."""
import numpy as np

from dsp import (band, bell, burning, count, db, dice, drift, drive, endless, fit, from_onset, high, layers, loop, low, noise, RATE, shape, speed,
                 squeeze, unit)
from kit import clip, main, pack, snap, sound

IRON = "33-metal-clang-sounds-cast-iron-pans/cast iron clangs - Marker #%d.wav"


def steady(points, n):
    """A line that comes back to where it began: a sum of slow turns that fit the loop."""
    t = np.arange(count(n)) / RATE
    return sum(a * np.sin(2 * np.pi * k * t / n + p) for k, a, p in points)


def ringed(x, n):
    """Noise as a ring: what lies behind the end is blended into the start."""
    return loop(x, n, min(0.5, len(x) / RATE - n - 0.055))


def beats(pieces, n, per_loop, seed, late=0.012, swing=5.0):
    """The same kind of blow again and again around a loop, never quite alike."""
    r = dice(seed)
    out = np.zeros(count(n))
    for i in range(per_loop):
        x = unit(speed(pieces[r.integers(len(pieces))], r.uniform(0.92, 1.08))) * db(-r.uniform(0, swing))
        at = count(max(0.0, i * n / per_loop + r.uniform(-late, late)))
        out[(at + np.arange(len(x))) % len(out)] += x
    return out


@sound("tracks_loop", kind="loop", ending="ogg")
def tracks():
    """A tank drives: diesel below, links that clatter over the wheels, a little squeal."""
    n = 3.6
    engine = ringed(clip(187676, 0.2, 4.35), n)
    idle = ringed(low(clip(340669, 0.0, 4.2 * 0.62, speed=0.62), 420), n)
    links = [low(fit(from_onset(pack(IRON % k, speed=0.62), -20), 0.16), 2600) for k in (3, 7, 12, 18, 25)]
    links = [shape(x, [(0, 0), (0.05, -10), (0.16, -50)]) for x in links]
    clatter = beats(links, n, 40, 500)
    plates = beats([shape(low(from_onset(clip(k), -20), 700)[:count(0.2)], [(0, 0), (0.08, -10), (0.2, -50)]) for k in (369110, 369111)], n, 20, 501)
    diesel = ringed(high(clip(333917, 4.0, 8.15), 150), n)
    x = layers((engine, 0), (idle, -2), (diesel, -4), (clatter, -6), (plates, -7), seconds=n)
    return endless(x, lambda y: drive(y, 5))


@sound("wheels_loop", kind="loop", ending="ogg")
def wheels():
    """A light car on gravel."""
    n = 3.4
    engine = ringed(clip(340669, 0.0, 4.0 * 1.25, speed=1.25), n)
    truck = ringed(low(clip(406194, 2.0, 6.0), 2400), n)
    road = ringed(high(clip(152657, 1.6, 5.7), 500), n)
    x = layers((engine, 0), (truck, -3), (road, -13), seconds=n)
    return endless(x, lambda y: bell(drive(y, 4), 1700, 2, 0.8))


@sound("rotor_loop", kind="loop", ending="ogg")
def rotor():
    """A gunship: the slap of the blades over a turbine."""
    n = 3.2
    near = ringed(clip(187678, 0.0, 4.2), n)
    far = ringed(low(clip(184412, 0.0, 4.2), 600), n)
    x = layers((near, 0), (far, -5), seconds=n)
    return endless(x, lambda y: drive(bell(y, 90, 4, 0.8), 3))


@sound("jet_loop", kind="loop", ending="ogg")
def jet():
    """A jet engine: roar, and the whine of the fan."""
    n = 3.6
    roar = ringed(clip(184723, 1.0, 5.3), n)
    whine = ringed(high(clip(187734, 2.0, 6.3), 700), n)
    deep = ringed(low(clip(237974, 4.0, 8.3), 300), n)
    return endless(layers((roar, 0), (whine, -9), (deep, -7), seconds=n), lambda y: drive(y, 4))


def swarm_voice(n, seed, tones, index, sway, vowels):
    """Many throats on few notes; every line comes back to its start, so it can go on for ever."""
    t = np.arange(count(n)) / RATE
    r = dice(seed)
    x = np.zeros(len(t))
    for i, hz in enumerate(tones):
        hz = round(hz * n) / n
        bend = steady([(1 + i % 3, 0.5, r.uniform(0, 6)), (3 + i % 2, 0.3, r.uniform(0, 6)), (sway + i, 0.35, r.uniform(0, 6))], n)
        p = 2 * np.pi * hz * t + 1.8 * bend
        ratio = [0.5, 1.5, 2.0, 1.0][i % 4]
        turn = 2 * np.pi * round(hz * ratio * n) / n * t + r.uniform(0, 6)
        x += np.sin(p + index * (1 + 0.5 * steady([(2 + i, 1, r.uniform(0, 6))], n)) * np.sin(turn)) / (1 + 0.35 * i)
    x = unit(x)
    row = np.concatenate([x, x])
    said = np.zeros(len(row))
    for hz, q, g, k in vowels:
        breath = np.tile(0.55 + 0.45 * steady([(k, 1, r.uniform(0, 6))], n), 2)
        a = band(row, hz * (1 - 0.5 / q), hz * (1 + 0.5 / q))
        said += unit(a) * db(g) * breath
    return said[len(x):]


@sound("hover_loop", kind="loop", ending="ogg")
def hover():
    """Chaos on the ground: something alive that is held up by a field. It hums and purrs, it does not sing."""
    n = 4.0
    t = np.arange(count(n)) / RATE
    hum = ringed(sum(burning(hz * (1 + 0.02 * drift(n + 1.2, 515 + i, 1.5)), n + 1.2, 525 + 3 * i, 9) / (1 + 0.3 * i) for i, hz in enumerate([64, 97, 139, 211, 318])), n)
    voice = swarm_voice(n, 520, [58, 61.5, 87, 92.5, 131], 2.8, 7, [(170, 2, 0, 3), (430, 4, -3, 5), (820, 5, -6, 4), (1900, 6, -13, 7)])
    field = ringed(clip(348857, 0.0, 2.95, speed=0.62), n)
    air = ringed(band(noise(n + 1.0, 521, 1.5), 500, 5200), n) * (0.6 + 0.4 * steady([(6, 0.7, 0), (13, 0.3, 1)], n))
    purr = 0.45 + 0.55 * np.abs(np.sin(np.pi * 46 / n * t + 0.8 * steady([(3, 0.6, 0), (5, 0.4, 2)], n))) ** 1.5
    x = layers((hum, 0), (voice, -5), (field, -5), (air, -10), seconds=n)
    return endless(x * purr, lambda y: drive(y, 5))


@sound("glider_loop", kind="loop", ending="ogg")
def glider():
    """Chaos in the air: higher, thin wings that sing."""
    n = 4.0
    voice = swarm_voice(n, 530, [146, 219.5, 293, 440.5, 587], 1.7, 9, [(300, 3, -3, 4), (760, 5, 0, 3), (1350, 7, -5, 5), (2900, 8, -13, 8)])
    t = np.arange(count(n)) / RATE
    wings = ringed(band(noise(n + 1.0, 531, 1.0), 900, 6500), n) * (0.5 + 0.5 * np.sin(2 * np.pi * 58 / n * t) ** 2) * (0.7 + 0.3 * steady([(3, 1, 1)], n))
    rush = ringed(low(clip(162417, 0.2, 5.2), 1500), n)
    return endless(layers((voice, 0), (wings, -11), (rush, -9), seconds=n), lambda y: drive(y, 4))


@sound("step", 3)
def step(take):
    """The foot of a walker: iron on ground, then the joint takes the load."""
    n = 0.62
    plate = from_onset(clip([369082, 369119, 369112][take], speed=0.8), -20)
    iron = from_onset(clip([340632, 209772, 340709][take], [0, 0.2, 0.16][take], speed=0.8), -20)
    clang = from_onset(clip([326841, 326795, 326800][take], speed=0.3), -18)
    ground = shape(low(clip(368258, [1.17, 1.72, 2.1][take], [1.6, 2.1, 2.5][take]), 4000), [(0, 0), (0.2, -10), (0.43, -60)])
    joint = band(clip(393663, 0.4, 0.8), 900, 6000)
    x = layers((band(plate, 60, 1200), -6), (shape(band(iron, 110, 3800), [(0, 0), (0.12, -8), (0.4, -50)]), 0), (shape(clang, [(0, 0), (0.1, -8), (0.4, -46)]), -8),
               (ground, -5), (shape(joint, [(0, -20), (0.05, 0), (0.3, -40)]), -13, 0.12), seconds=n)
    return shape(drive(snap(x, 3), 4), [(0, 0), (0.12, 0), (0.35, -12), (n, -62)])


@sound("boots", 3)
def boots(take):
    """A squad runs past: two men on earth and gravel, never in step."""
    n = 0.56
    earth, gravel = 395564, 394859
    men = [[(earth, 4.19, 1.0, 0), (gravel, 5.29, 1.0, -5)], [(earth, 2.09, 1.12, 0), (gravel, 6.03, 1.0, -3)], [(earth, 6.14, 1.05, 0), (gravel, 1.04, 0.9, -4)]][take]
    parts = [(band(clip(number, at, at + n * fast, fast), 90, 5000), gain) for number, at, fast, gain in men]
    gear = band(clip(396429, 0.1 + 0.33 * take, 0.6 + 0.33 * take), 900, 7000)
    x = squeeze(layers(*parts, (gear, -14), seconds=n), -16, 2.5)
    return shape(drive(bell(x, 230, 5, 0.7), 3), [(0, 0), (0.42, 0), (n, -62)])


if __name__ == "__main__":
    main()

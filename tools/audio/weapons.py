"""Weapons: guns from recordings of real guns, energy weapons built up from tones, noise and sparks."""
import numpy as np

from dsp import (band, burning, count, crackle, curve, db, dice, drift, drive, endless, ends, fit, from_onset, high, layers, loop, low, noise,
                 outdoors, phase, RATE, ring, shape, sweep_low, times, unit)
from kit import bang, clip, main, pack, snap, sound


def gun(seconds, parts, fall, punch=4.0, land=None):
    """Recordings laid on top of each other so that all go off in the same instant."""
    x = drive(snap(layers(*parts, seconds=seconds)), punch)
    if land:
        x = outdoors(x, **land)
    return shape(fit(x, seconds), fall)


@sound("bullet", 3)
def bullet(take):
    """One round of an autocannon."""
    body = [clip(212600, 0.30, 0.56), clip(166192, 0.575, 0.85), clip(67581, 0.0, 1.0)][take]
    crack = [clip(162403), clip(162397), clip(162398)][take]
    thump = [clip(239138), clip(162258), clip(239138, speed=0.88)][take]
    return gun(0.25, [(bang(body, 0, 0.25, 0.2), 0), (high(bang(crack, 0, 0.12), 900), -6), (low(bang(thump, 0, 0.11), 420), -3),
                      (low(from_onset(clip(186945)), 160), -8)],
               [(0, 0), (0.05, 0), (0.11, -9), (0.18, -22), (0.25, -62)], 6)


@sound("shell", 3)
def shell(take):
    """The gun of a tank: crack, a body that rolls out, the breech."""
    body = [clip(67505), clip(239137), clip(67527)][take]
    crack = [clip(67524), clip(67508), clip(67514)][take]
    boom = [clip(186951), clip(186952, speed=0.9), clip(186929, speed=0.8)][take]
    clank = [clip(340632, 0.0, 0.6), clip(48980, 0.04, 0.6), clip(209772, 0.23, 0.9)][take]
    return gun(1.1, [(bang(body, 0, 1.1), 0), (bang(crack, 0, 0.6), -2), (low(from_onset(boom, -20), 900), -1), (high(from_onset(clank, -20), 350), -25, 0.42)],
               [(0, 0), (0.14, 0), (0.4, -9), (0.8, -22), (1.1, -62)], 6, dict(seed=20 + take, seconds=0.9, wet=-15, dark=2600))


@sound("howitzer", 3, ending="ogg")
def howitzer(take):
    """A heavy gun that is heard from far away: more below, and the land answers."""
    body = [bang(clip(67514, speed=0.8), 0, 0.9), bang(clip(239137), 1, 1.2, 0.5), bang(clip(67518, speed=0.75), 0, 1.0)][take]
    boom = [clip(258195), clip(434425), clip(434424, speed=0.9)][take]
    roar = [bang(clip(67527, speed=0.8), 0, 2.4), bang(clip(186949, speed=0.85), 0, 2.4), bang(clip(67524, speed=0.7), 0, 2.4)][take]
    far = [clip(184275, 0.0, 2.6), clip(182050, 0.1, 2.8), clip(184275, 6.0, 9.0)][take]
    return gun(2.5, [(body, 0), (roar, 0), (low(from_onset(boom, -20), 300), 1), (low(from_onset(far, -20), 1800), -13, 0.16)],
               [(0, 0), (0.2, 0), (0.7, -8), (1.5, -20), (2.5, -62)], 5, dict(seed=30 + take, seconds=1.8, wet=-11, dark=1700, spread=0.7))


@sound("mortar", 3, ending="ogg")
def mortar(take):
    """A dull launch out of a tube, with the puff after it."""
    puff = [bang(clip(162361), 0, 0.9), bang(clip(162361, speed=0.86), 0, 0.9), bang(clip(186930, speed=1.1), 0, 0.9)][take]
    pop = bang(clip(161970, speed=[0.55, 0.62, 0.5][take]), 0, 0.3)
    tube = [128, 146, 115][take]
    blow = shape(noise(0.03, 40 + take, 3), [(0, 0), (0.012, -12), (0.03, -60)])
    hollow = ring(fit(blow, 0.8), [tube, tube * 3.02, tube * 5.1, tube * 7.2], [0.42, 0.26, 0.16, 0.1], [0, -5, -11, -16])
    thump = low(from_onset(clip([434423, 434430, 434431][take]), -18), 200)
    return gun(1.0, [(low(puff, 2600), 0), (low(pop, 1800), -6), (hollow, -3), (thump, -1)],
               [(0, 0), (0.1, 0), (0.45, -14), (0.8, -30), (1.0, -62)], 3, dict(seed=44 + take, seconds=0.8, wet=-17, dark=1500))


@sound("rocket", 3)
def rocket(take):
    """Ignition, then the rush of a motor that leaves."""
    launch = bang(clip(249298), take, 1.0, 1.2, -16)
    n = 0.95
    rush = noise(n, 60 + take, 2.0)
    flutter = 1 + 0.35 * drift(n, 63 + take, 38)
    away = curve([(0, 5200), (0.12, 6500), (0.5, 2300), (n, 700)], n)
    rush = sweep_low(rush, away) * flutter
    rush = shape(rush, [(0, -18), (0.05, -2), (0.16, 0), (0.45, -7), (n, -40)])
    hiss = shape(from_onset(clip(170824, speed=[1.0, 0.8, 1.2][take]), -20), [(0, -4), (0.1, 0), (0.5, -10), (0.9, -60)])
    roar = shape(low(clip(237974, 1.0 + take, 2.0 + take, speed=1.3), 700), [(0, -10), (0.08, 0), (0.4, -8), (0.75, -60)])
    return gun(n, [(launch, 0), (rush, -5), (sweep_low(fit(hiss, n), away * 1.6), -12), (roar, -4)],
               [(0, 0), (0.5, -2), (0.8, -18), (n, -62)], 3)


@sound("flak", 3)
def flak(take):
    """A lighter, metallic round against aircraft."""
    body = [clip(165393, 1.045, 1.4), clip(67583, 0.245, 0.45), clip(383796, 0.195, 0.5)][take]
    low_end = bang(clip(260939), take, 0.2, 0.12)
    barrel = ring(fit(shape(noise(0.012, 70 + take), [(0, 0), (0.012, -30)]), 0.33), [331, 487, 742, 1190], [0.22, 0.17, 0.12, 0.08], [0, -2, -5, -9])
    crack = high(bang(clip([67507, 67506, 67505][take]), 0, 0.1), 1200)
    return gun(0.34, [(from_onset(body, -20), 0), (low(low_end, 380), -5), (barrel, -12), (crack, -7)],
               [(0, 0), (0.05, 0), (0.15, -10), (0.27, -26), (0.34, -62)], 5)


# --- energy ---------------------------------------------------------------------------------------

def zap(seconds, seed, top, end, fall):
    """The moment a ray is let loose: a bright tone that dives within a few hundredths of a second."""
    t = np.arange(count(seconds)) / RATE
    hz = (end + (top - end) * np.exp(-t / fall)) * (1 + 0.02 * drift(seconds, seed, 60))
    x = np.sin(phase(hz) + 2.6 * np.exp(-t / (2 * fall)) * np.sin(phase(hz * 1.414)) + 1.2 * band(noise(seconds, seed + 1), 60, 900) * 4)
    return shape(x, [(0, 0), (fall, -2), (4 * fall, -20), (7 * fall, -60)])


def ray(take, n, base, hold, seed, weight):
    """A burning lance: the zap, glowing bands that sink, torn air, sparks, and a blow below."""
    sink = curve([(0, base * 1.5), (0.05, base), (hold, base * 0.80), (n, base * 0.5)], n)
    glow = sum(burning(sink * r, n, seed + 10 * i, w) * db(g) for i, (r, w, g) in enumerate(
        [(1.0, 60, 0), (1.47, 85, -2), (2.09, 110, -4), (2.77, 140, -7), (3.9, 190, -10)]))
    flicker = 0.35 + 0.65 * np.abs(drift(n, seed + 60, 170)) + 0.4 * np.abs(drift(n, seed + 61, 47))
    held = [(0, -5), (0.03, 0), (hold, -3), (hold + 0.09, -20), (hold + 0.3, -60)]
    glow = shape(drive(unit(glow * flicker), 8), held)
    torn = band(noise(n, seed + 62, 1.0), 900, 11000) * (0.15 + np.abs(drift(n, seed + 63, 260))) * flicker
    torn = shape(sweep_low(torn, curve([(0, 13000), (hold, 5200), (n, 1200)], n)), [(0, 0), (hold, -5), (hold + 0.1, -18), (n, -56)])
    fizz = shape(high(crackle(n, seed + 64, curve([(0, 1600), (hold, 420), (n, 25)], n), (-24, 0)), 1300), [(0, 0), (hold, -5), (n, -34)])
    spark = np.tile(ends(pack("electricity-sound-effects-0/continuousspark.wav", speed=[0.8, 1.0, 0.7][take]), 0.002, 0.01), 6)
    spark = shape(high(fit(spark, n), 500), held)
    blow = shape(low(from_onset(clip([186951, 94185, 186952][take], speed=1.2), -20), 300), [(0, 0), (0.22, -12), (0.5, -60)])
    drop = shape(burning(curve([(0, 170), (0.12, 62), (n, 38)], n), n, seed + 65, 14), [(0, 0), (0.16, -5), (0.42, -60)])
    crack = high(from_onset(clip([195439, 162403, 67506][take]), -20), 1200)
    x = layers((zap(n, seed + 70, base * 9, base * 0.9, [0.022, 0.018, 0.026][take]), -1), (glow, -2), (torn, -4), (fizz, -7), (spark, -9),
               (blow, -3 + weight), (drop, -5 + weight), (shape(crack, [(0, 0), (0.02, -7), (0.10, -60)]), -2), seconds=n)
    return outdoors(drive(snap(x, 4), 6), seed + 71, 0.9, -15, 3600)


@sound("beam", 3)
def beam(take):
    """The bright lance of the Alliance."""
    n = 0.82
    x = ray(take, n, [760, 900, 640][take], [0.32, 0.27, 0.37][take], 80 + 100 * take, 0)
    return shape(fit(x, n), [(0, 0), (0.5, 0), (n, -62)])


@sound("rail", 2, ending="ogg")
def rail(take):
    """The same family, but a shot that shakes the ground."""
    real = [bang(clip(155790), 0, 1.7), bang(clip(162260), 0, 1.7)][take]
    boom = from_onset(clip([258195, 434425][take]), -20)
    n = 1.9
    x = ray(take, 1.7, [430, 500][take], 0.18, 1080 + 100 * take, 3)
    coil = burning(curve([(0, 3400), (0.25, 1500), (n, 260)], n), n, 1140 + take, 45) + 0.6 * burning(curve([(0, 5050), (0.25, 2230), (n, 390)], n), n, 1150 + take, 60)
    coil = shape(coil, [(0, -6), (0.06, 0), (0.9, -20), (n, -60)])
    y = drive(layers((real, 0), (fit(x, 1.7), -2), (low(boom, 200), -1), (coil, -14), seconds=n), 4)
    y = outdoors(y, 1160 + take, 1.6, -13, 2400, spread=0.6)
    return shape(fit(y, n), [(0, 0), (0.3, 0), (0.9, -14), (n, -62)])


def throat(x, vowels):
    """Mouth resonances that wander: a list of (time, first, second, third) in Hz."""
    v = np.array(vowels, float)
    out = np.zeros_like(x)
    t = times(x)
    step = 240
    for k, q, g in ((1, 5.0, 0), (2, 7.0, -4), (3, 9.0, -9)):
        hz = np.interp(t, v[:, 0], v[:, k])
        y, z1, z2 = np.zeros_like(x), 0.0, 0.0
        from scipy.signal import iirpeak, lfilter
        state = np.zeros(2)
        for i in range(0, len(x), step):
            b, a = iirpeak(min(hz[i], RATE * 0.4), q, fs=RATE)
            y[i:i + step], state = lfilter(b, a, x[i:i + step], zi=state)
        out += y * db(g)
    return out


@sound("bolt", 3)
def bolt(take):
    """A pulse of Chaos: a wet, throaty tone that drops, and a weight behind it."""
    n = 0.5
    t = np.arange(count(n)) / RATE
    top, end = [(410, 92), (330, 74), (520, 108)][take]
    hz = end + (top - end) * np.exp(-t / [0.055, 0.075, 0.045][take])
    hz = hz * (1 + 0.03 * drift(n, 160 + take, 45))
    m = np.sin(phase(hz * [0.5, 0.75, 1.5][take]))
    m2 = np.sin(phase(hz * 2.51) + 1)
    tone = np.sin(phase(hz) + (4.5 * np.exp(-t / 0.09) + 0.8) * m + 1.7 * np.exp(-t / 0.05) * m2)
    tone += 0.6 * np.sin(phase(hz * 1.013) + (3.5 * np.exp(-t / 0.11) + 0.6) * m)
    said = throat(drive(tone, 6), [(0, 950, 2100, 3600), (0.09, 620, 1250, 2700), (0.3, 330, 760, 2300)])
    slime = from_onset(pack(f"40-cc0-water-splash-slime-sfx/{['slime_05', 'slime_09', 'slime_12'][take]}.ogg", speed=0.7), -16)
    spit = shape(band(noise(n, 164 + take), 1400, 7500), [(0, 0), (0.012, -8), (0.07, -26), (0.2, -60)])
    weight = shape(low(from_onset(clip([434426, 186945, 434429][take], speed=1.35), -18), 220), [(0, 0), (0.12, -6), (0.35, -60)])
    x = layers((unit(tone), -7), (said, 0), (slime, -11), (spit, -4), (weight, -2), seconds=n)
    x = shape(drive(snap(x, 3), 5), [(0, 0), (0.07, 0), (0.2, -12), (0.4, -34), (n, -62)])
    return shape(fit(outdoors(x, 168 + take, 0.4, -17, 1800), 0.62), [(0, 0), (0.4, 0), (0.62, -62)])


@sound("arc", 3)
def arc(take):
    """A spark that jumps: the snap, the hum of the current, the crackle of the air."""
    n = [0.55, 0.62, 0.5][take]
    t = np.arange(count(n)) / RATE
    spark = pack(f"electricity-sound-effects-0/{['spark', 'continuousspark', 'spark'][take]}.wav", speed=[1.0, 0.9, 0.8][take])
    sparks = np.tile(ends(spark, 0.002, 0.01), 4)
    snapped = high(from_onset(clip([195439, 162261, 243778][take]), -16), 300)
    current = band(noise(n, 180 + take, 1.0), 500, 9000)
    beat = np.abs(np.sin(2 * np.pi * [50, 60, 43][take] * t + 0.4 * drift(n, 183 + take, 25))) ** 6
    jump = np.repeat(dice(186 + take).choice([0.15, 1.0, 0.6], 200), count(0.011))[:len(t)]
    current = shape(current * (0.12 + beat) * jump, [(0, 0), (0.2, -4), (0.4, -16), (n, -60)])
    buzz = np.tanh(6 * np.sin(2 * np.pi * [100, 120, 86][take] * t + 2.0 * np.sin(2 * np.pi * [50, 60, 43][take] * t)))
    buzz = shape(band(buzz * jump, 90, 3000), [(0, 0), (0.18, -5), (0.35, -20), (n, -60)])
    snaps = shape(high(crackle(n, 189 + take, curve([(0, 700), (n, 40)], n), (-22, 0)), 900), [(0, 0), (n, -20)])
    x = layers((shape(snapped, [(0, 0), (0.05, -6), (0.22, -60)]), 0), (sparks, -5), (current, -4), (buzz, -7), (snaps, -6), seconds=n)
    return shape(drive(snap(x, 4), 6), [(0, 0), (0.25, -2), (n, -62)])


@sound("bomb", 2, ending="ogg")
def bomb(take):
    """The rack lets go, the bomb falls away."""
    n = 0.95
    latch = [clip(340520), clip(48980, 0.03)][take]
    clunk = from_onset(clip([340632, 209772][take]), -20)
    air = noise(n, 200 + take, 2.5) * (1 + 0.4 * drift(n, 202 + take, 24))
    t = np.arange(count(n)) / RATE
    whistle = np.sin(phase(curve([(0, [1250, 1080][take]), (n, [640, 560][take])], n)) + 1.6 * drift(n, 204 + take, 60)) * band(noise(n, 206 + take), 2, 60)
    fall = shape(sweep_low(air, curve([(0, 1200), (0.35, 2600), (n, 700)], n)), [(0, -30), (0.25, 0), (0.6, -5), (n, -40)])
    x = layers((from_onset(latch, -20), 0), (low(clunk, 1500), -2), (fall, -6), (shape(whistle, [(0, -40), (0.2, -4), (0.6, 0), (n, -40)]), -13), seconds=n)
    return shape(drive(x, 3), [(0, 0), (0.6, -3), (n, -62)])


@sound("flame_loop", kind="loop", ending="ogg")
def flame():
    """A jet of burning fuel."""
    n = 4.2
    torch, burner, wide = clip(244230, 2.0, 2.0 + n), clip(182119, 1.0, 1.0 + n), clip(166544, 8.0, 8.0 + n)
    rag = band(noise(n, 210, 2.5), 90, 3200) * (1 + 0.6 * drift(n, 211, 17)) * (1 + 0.35 * drift(n, 212, 48))
    x = layers((torch, 0), (high(burner, 130), -3), (high(wide, 300), -3), (rag, -5), (high(clip(70895, 5.0, 5.0 + n), 400), -5), seconds=n)
    return endless(loop(x, 3.2, 0.7), lambda y: drive(y, 4))


@sound("drill_loop", kind="loop", ending="ogg")
def drill():
    """A drill as big as a car eats into armour and rock."""
    n = 4.2
    motor = clip(340592, 0.5, 4.6, speed=0.55)
    beat, bit = clip(271662, 3.0, 5.7, speed=0.62), clip(386250, 1.7, 5.0, speed=0.72)
    stone, metal = clip(318203, 4.0, 4.0 + n), clip(340521, 1.0, 1.0 + n * 0.8, speed=0.8)
    turn = 0.72 + 0.28 * np.sin(2 * np.pi * 10.0 * np.arange(count(n)) / RATE)
    x = layers((beat, 0), (bit, -3), (motor, -3), (fit(stone, n) * turn, -9), (fit(low(metal, 5000), n) * turn, -12), seconds=n)
    return endless(loop(x, 3.0, 0.6), lambda y: drive(y, 5))


if __name__ == "__main__":
    main()

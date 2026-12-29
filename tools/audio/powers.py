"""Support powers and superweapons."""
import numpy as np

from dsp import (band, bell, count, crackle, curve, db, dice, drift, drive, endless, fit, from_onset, high, layers, loop, low, noise, outdoors,
                 phase, RATE, ring, room, shape, sweep_low, unit)
from kit import arc_weld, clip, main, pack, rain, snap, sound, stones


def horn(hz, seconds, seed, bright=3.0):
    """A big horn: the tone brightens when it is blown harder."""
    t = np.arange(count(seconds)) / RATE
    x = np.zeros(len(t))
    for i, detune in enumerate((1.0, 1.004, 0.997)):
        p = phase(hz * detune * (1 + 0.003 * drift(seconds, seed + i, 6)))
        push = 0.3 + bright * np.minimum(1, t / 0.14) * (0.8 + 0.2 * drift(seconds, seed + 4 + i, 4))
        x += np.sin(p + push * np.sin(p + 0.4 * i))
    rasp = band(noise(seconds, seed + 9, 1.0), 300, 2600) * (0.5 + 0.5 * np.sin(phase(np.full(len(t), hz)))) ** 2
    return low(drive(unit(x), 5) + 0.06 * rasp, 2800)


@sound("siren", kind="sign", ending="ogg")
def siren():
    """An old siren on a roof: a wheel that chops air, run up twice."""
    n = 6.0
    f = curve([(0, 150), (1.3, 418), (2.3, 440), (3.3, 300), (4.2, 440), (4.7, 440), (n, 235)], n)
    f = f * (1 + 0.004 * drift(n, 800, 9))
    p = phase(f)
    chop = np.maximum(0, np.sin(p)) ** 0.6 - 0.45
    second = np.maximum(0, np.sin(p * 1.2 + 1)) ** 0.6 - 0.45
    air = band(noise(n, 801, 1.0), 300, 5000) * (np.maximum(0, np.sin(p)) ** 2)
    x = unit(chop) + 0.7 * unit(second) + 0.22 * unit(air)
    x = bell(bell(high(low(drive(unit(x), 7), 3600), 190), 900, 4, 0.8), 1900, 3, 0.9)
    motor = low(drive(np.sin(p / 6) + 0.5 * np.sin(p / 3), 6), 500)
    x = layers((x, 0), (motor, -20), seconds=n)
    x = shape(x, [(0, -9), (0.35, -3), (1.2, 0), (4.8, 0), (5.6, -12), (n, -40)])
    return shape(fit(outdoors(x, 803, 1.6, -9, 2600, spread=0.5), n), [(0, 0), (5.4, 0), (n, -62)])


@sound("orbital_charge", ending="ogg")
def orbital_charge():
    """Three seconds: the sky gathers power, everything tightens."""
    n = 3.0
    t = np.arange(count(n)) / RATE
    k = t / n
    f = 70 * 2 ** (2.6 * k ** 1.6)
    core = np.zeros(len(t))
    for i, r in enumerate((1, 1.5, 2.01, 3.02)):
        core += np.sin(phase(f * r) + (0.6 + 3.5 * k ** 2) * np.sin(phase(f * r * 1.5) + i)) / (1 + 0.4 * i)
    pulse = 0.55 + 0.45 * np.sin(phase(5 + 27 * k ** 2))
    air = band(noise(n, 810, 1.0), 400, 9000) * (0.4 + 0.6 * pulse)
    air = sweep_low(air, curve([(0, 700), (n, 9000)], n))
    glass = np.sin(phase(f * 16.1) + 2.2 * np.sin(phase(f * 5.03))) * (0.5 + 0.5 * drift(n, 811, 18))
    sparks = high(crackle(n, 812, curve([(0, 4), (n, 420)], n), (-24, 0)), 1400)
    ground = low(loop(clip(186924, 0.5, 4.6), 3.0, 0.6), 160)
    x = layers((core * pulse, 0), (air, -9), (glass, -17), (sparks, -14), (fit(ground, n), -8), seconds=n)
    x = shape(drive(x, 5), [(0, -22), (0.6, -14), (1.8, -7), (2.85, 0), (2.94, -2), (n, -50)])
    return fit(outdoors(x, 813, 0.8, -18, 3500), n)


@sound("orbital_strike", ending="ogg")
def orbital_strike():
    """The column of fire stands for three seconds and burns whatever is below."""
    n = 4.0
    t = np.arange(count(n)) / RATE
    hold = [(0, 0), (0.25, -2), (2.8, -3), (3.15, -16), (n, -60)]
    core = np.zeros(len(t))
    for i, hz in enumerate((62, 93.4, 124.8, 187, 311)):
        w = hz * (1 + 0.02 * drift(n, 820 + i, 9))
        core += np.sin(phase(w) + (2.6 + 1.2 * drift(n, 825 + i, 6)) * np.sin(phase(w * 1.504) + i)) / (1 + 0.25 * i)
    tear = band(noise(n, 830, 1.0), 700, 8000) * (0.5 + 0.5 * np.abs(drift(n, 831, 130)))
    ticks = 1 + 0.5 * np.exp(-((t % 0.3) / 0.05))
    fire = loop(clip(244230, 3.0, 7.9), 4.0, 0.6)
    roar = loop(low(clip(186924, 1.0, 6.0), 500), 4.0, 0.6)
    hit = from_onset(clip(114047), -20)
    crack = from_onset(clip(67506), -20)
    burn = rain([s[:count(0.2)] for s in stones(0.25)], n, 832, 90, 0.1, 1.0, 0.5, 1.4)
    snaps = high(crackle(n, 833, curve([(0, 500), (2.9, 260), (n, 8)], n), (-24, 0)), 1500)
    x = layers((shape(core * ticks, hold), -3), (shape(tear * ticks, hold), -8), (shape(fit(fire, n), hold), -5), (shape(fit(roar, n), hold), -1),
               (hit, 0), (crack, -2), (burn, -14), (shape(snaps, hold), -12), seconds=n)
    return shape(fit(outdoors(drive(snap(x, 4), 6), 834, 1.8, -13, 2400, spread=0.6), n), [(0, 0), (2.9, 0), (3.3, -10), (n, -62)])


@sound("doom_launch", ending="ogg")
def doom_launch():
    """The doors are open, the motor lights, the rocket leaves over the hills."""
    n = 4.8
    away = curve([(0, 9000), (1.6, 8000), (3.2, 2200), (n, 500)], n)
    first = from_onset(clip(151402), -14)
    motor = clip(237974, 0.5, 0.5 + n)
    rag = noise(n, 840, 2.2) * (1 + 0.5 * drift(n, 841, 34)) * (1 + 0.4 * drift(n, 842, 90))
    burner = clip(244230, 1.0, 1.0 + n)
    crackling = high(crackle(n, 843, curve([(0, 260), (1.5, 220), (n, 20)], n), (-20, 0), 0.0009), 250)
    thump = from_onset(clip(114046), -20)
    x = layers((fit(first, n), 0), (motor, 0), (rag, -4), (burner, -8), (crackling, -9), (low(thump, 900), -3), seconds=n)
    x = sweep_low(drive(snap(x, 4), 7), away)
    return shape(fit(outdoors(x, 844, 2.2, -13, 2000, spread=0.7), n), [(0, -4), (0.15, 0), (1.8, 0), (3.2, -9), (n, -62)])


@sound("doom_fall", ending="ogg")
def doom_fall():
    """Three seconds of something huge that comes down: a scream that sinks, a roar that grows."""
    n = 3.05
    t = np.arange(count(n)) / RATE
    k = t / n
    f = curve([(0, 1650), (1.2, 1380), (2.4, 820), (n, 430)], n) * (1 + 0.012 * drift(n, 850, 14))
    scream = np.sin(phase(f) + 1.4 * np.sin(phase(f * 0.5)) + 2.0 * band(noise(n, 851), 20, 260) * 3) + 0.6 * np.sin(phase(f * 1.51) + 1.1 * np.sin(phase(f * 0.75)))
    scream = scream * (0.75 + 0.25 * drift(n, 852, 40))
    air = noise(n, 853, 1.5) * (1 + 0.45 * drift(n, 854, 28))
    air = bell(sweep_low(air, curve([(0, 1200), (n, 7500)], n)), 700, 5, 0.7)
    roar = clip(237974, 1.0, 1.0 + n) * k ** 1.5
    jet = clip(189446, 7.4, 7.4 + n)
    x = layers((scream, -7), (air, -3), (fit(roar, n), -2), (fit(jet, n), -5), seconds=n)
    return shape(drive(x, 6), [(0, -26), (0.5, -17), (1.6, -8), (2.7, 0), (3.0, 0), (n, -40)])


def abyss(n, seed, low_hz, index):
    """The breath of the rift: deep tones that beat against each other behind moving mouths."""
    x = np.zeros(count(n))
    for i, r in enumerate((1, 1.06, 1.5, 2.12, 3.17)):
        w = low_hz * r * (1 + 0.03 * drift(n, seed + i, 2.5))
        x += np.sin(phase(w) + index * (1 + 0.6 * drift(n, seed + 10 + i, 3)) * np.sin(phase(w * [0.5, 1.5, 0.75, 1.01, 0.5][i]))) / (1 + 0.3 * i)
    return unit(x)


@sound("rift_open", ending="ogg")
def rift_open():
    """The air is torn open: a pull backwards, the rip, the dark behind it."""
    n = 3.4
    pull = from_onset(clip(113747), -20)[:count(1.0)][::-1]
    rip = from_onset(clip(121942), -20)
    tear = band(noise(n, 860, 1.0), 300, 7000) * (0.4 + 0.6 * np.abs(drift(n, 861, 75)))
    tear = shape(sweep_low(tear, curve([(0, 1500), (0.95, 7500), (n, 700)], n)), [(0, -30), (0.9, -4), (1.0, 0), (1.5, -10), (n, -46)])
    voice = shape(drive(abyss(n, 862, 41, 2.8), 6), [(0, -24), (0.9, -8), (1.05, 0), (2.2, -6), (n, -50)])
    cry = abyss(n, 880, 330, 1.6) * band(noise(n, 881), 2, 30)
    cry = shape(band(cry, 300, 3500), [(0, -40), (0.9, -6), (1.1, 0), (2.0, -14), (n, -60)])
    slime = shape(pack("40-cc0-water-splash-slime-sfx/slime_03.ogg", speed=0.45), [(0, 0), (1.5, -30)])
    x = layers((pull, -3), (rip, 0, 0.93), (tear, -7), (voice, -2), (cry, -11), (slime, -13, 0.9), seconds=n)
    return shape(fit(outdoors(drive(x, 5), 884, 1.8, -12, 1900, spread=0.6), n), [(0, 0), (1.8, 0), (2.6, -12), (n, -62)])


@sound("rift_loop", kind="loop", ending="ogg")
def rift():
    """The storm in the rift."""
    n = 5.0
    voice = loop(drive(abyss(n + 1.4, 890, 41, 2.6), 5), n, 1.0)
    wind = band(noise(n + 1.4, 900, 2.0), 160, 2600) * (1 + 0.5 * drift(n + 1.4, 901, 2.4))
    wind = loop(bell(wind, 520, 5, 1.4), n, 1.0)
    cries = band(abyss(n + 1.4, 902, 290, 1.4) * (0.5 + 0.5 * drift(n + 1.4, 903, 1.6)), 300, 3000)
    snaps = band(crackle(n + 1.4, 904, 24, (-20, 0), 0.0012), 300, 6000)
    return endless(layers((voice, 0), (wind, -4), (loop(cries, n, 1.0), -15), (loop(snaps, n, 0.6), -9), seconds=n), lambda y: drive(y, 4))


@sound("emp", ending="ogg")
def emp():
    """A flash that drinks the current out of every machine."""
    n = 2.4
    t = np.arange(count(n)) / RATE
    crack = high(from_onset(clip(195439), -18), 200)
    boom = low(from_onset(clip(434426), -18), 220)
    f = curve([(0, 2600), (0.12, 900), (0.8, 160), (n, 48)], n)
    drain = np.tanh(2.0 * np.sin(phase(f) + 2.4 * np.exp(-t / 0.5) * np.sin(phase(f * 1.41))))
    drain = shape(drain * (0.6 + 0.4 * np.sin(2 * np.pi * 50 * t)), [(0, -3), (0.05, 0), (0.7, -9), (1.8, -26), (n, -60)])
    wave = shape(sweep_low(noise(n, 910, 1.5), curve([(0, 9000), (0.5, 2600), (n, 300)], n)), [(0, 0), (0.1, -3), (0.6, -14), (n, -50)])
    snaps = high(crackle(n, 911, curve([(0, 900), (0.6, 90), (n, 6)], n), (-24, 0)), 1200)
    dead = from_onset(clip(186938, 1.0, 4.4, speed=1.7), -20)
    x = layers((crack, 0), (boom, 0), (drain, -4), (wave, -6), (snaps, -9), (shape(dead, [(0, -20), (0.3, 0), (1.9, -30)]), -10, 0.2), seconds=n)
    return shape(fit(outdoors(drive(snap(x, 4), 5), 912, 1.2, -15, 2600), n), [(0, 0), (0.9, 0), (1.6, -12), (n, -62)])


@sound("shield_up", ending="ogg")
def shield_up():
    """An energy shell closes: a rising hum that locks with a ring."""
    n = 2.0
    t = np.arange(count(n)) / RATE
    f = curve([(0, 82), (0.42, 220), (n, 220)], n)
    hum = np.zeros(len(t))
    for i, r in enumerate((1, 1.5, 2.0, 3.01)):
        hum += np.sin(phase(f * r * (1 + 0.004 * drift(n, 920 + i, 8))) + (1.5 * np.exp(-((t - 0.42) / 0.2) ** 2) + 0.5) * np.sin(phase(f * r * 2.01))) / (1 + 0.5 * i)
    hum = shape(hum * (0.8 + 0.2 * np.sin(2 * np.pi * 11 * t)), [(0, -18), (0.42, 0), (0.9, -7), (n, -56)])
    air = shape(sweep_low(high(noise(n, 925, 1.0), 500), curve([(0, 900), (0.42, 8500), (1.0, 2500), (n, 900)], n)), [(0, -24), (0.40, 0), (0.6, -14), (n, -60)])
    lock = low(from_onset(clip(369119), -20), 1500)
    glass = ring(np.concatenate([np.zeros(count(0.42)), shape(noise(0.008, 926), [(0, 0), (0.008, -30)]), np.zeros(count(n - 0.428))]),
                 [660, 991, 1487, 2210, 3320], [1.2, 0.9, 0.7, 0.5, 0.35], [0, -4, -7, -11, -15])
    x = layers((hum, 0), (air, -8), (lock, -3, 0.42), (glass, -13), seconds=n)
    return shape(fit(outdoors(drive(x, 3), 927, 0.9, -17, 3500), n), [(0, 0), (1.0, -1), (n, -62)])


@sound("drums", ending="ogg")
def drums():
    """War drums, chains, and the horn of the horde."""
    n = 3.6
    big = [low(from_onset(clip(369394), -20), 1200), low(from_onset(clip(328009), -20), 1200), low(from_onset(clip(369082, speed=0.8), -20), 500)]
    skin = [band(from_onset(clip(k), -20), 90, 2500) for k in (369112, 369119)]
    parts = []
    for i, (at, gain) in enumerate([(0.0, 0), (0.30, -7), (0.45, -5), (0.60, 0), (0.90, -6), (1.05, -4), (1.20, 0), (1.50, -7), (1.65, -5), (1.80, 1)]):
        parts += [(shape(big[i % 3], [(0, 0), (0.35, -8), (1.0, -50)]), gain, at), (skin[i % 2], gain - 6, at + 0.006 * (i % 3))]
    chain = from_onset(pack("33-metal-clang-sounds-cast-iron-pans/cast iron clangs - Marker #12.wav", speed=0.6), -20)
    parts += [(low(fit(chain, 0.3), 2500), -14, at) for at in (0.0, 0.6, 1.2, 1.8)]
    call = horn(87.3, 2.4, 940, 3.4) + 0.7 * horn(130.8, 2.4, 950, 2.6)
    call = shape(call, [(0, -30), (0.16, 0), (1.3, -1), (1.9, -14), (2.4, -60)])
    x = layers(*parts, (call, 0, 0.6), seconds=n)
    return shape(fit(outdoors(drive(x, 4), 955, 1.6, -11, 2200, spread=0.45), n), [(0, 0), (2.4, 0), (n, -62)])


@sound("swarm", ending="ogg")
def swarm():
    """A cloud of small repair drones arrives and gets to work."""
    n = 3.4
    t = np.arange(count(n)) / RATE
    r = dice(960)
    wings = np.zeros(count(n))
    for i in range(9):
        hz = r.uniform(150, 420) * (1 + 0.05 * drift(n, 961 + i, 5)) * (1 + 0.05 * np.cos(np.pi * np.clip((t - r.uniform(0.3, 1.2)) / 0.5, -1, 1)))
        wing = np.tanh(2.5 * np.sin(phase(hz)) + 1.2 * np.sin(phase(hz * 2.02)) + 0.8 * noise(n, 990 + i))
        wings += band(wing, 250, 4200) * (0.25 + 0.75 * np.maximum(0, drift(n, 975 + i, 2.2))) * r.uniform(0.4, 1)
    bees = layers((clip(345793, 1.0, 1.0 + n * 0.6, speed=0.6), 0), (clip(372595, 5.0, 5.0 + n * 0.8, speed=0.8), -2), seconds=n)
    arrive = shape(layers((wings, -2), (high(bees, 120), 0)), [(0, -14), (0.6, 0), (2.4, -3), (n, -46)])
    weld = arc_weld(2.0, 990, [(0.1, 0.3), (0.5, 0.62), (0.75, 1.1), (1.35, 1.5), (1.6, 1.9)])
    y = layers((arrive, 0), (weld, -9, 1.0), (clip(396240, 0.76, 1.9), -10, 1.3), (fit(from_onset(clip(386206), -24), 0.7), -14, 1.5), seconds=n)
    return shape(fit(room(drive(y, 4), 995, 0.5, -16, 4000), n), [(0, 0), (2.5, 0), (n, -62)])


@sound("sweep", ending="ogg")
def sweep():
    """The radar looks once around the whole field."""
    n = 2.8
    t = np.arange(count(n)) / RATE
    ping = np.zeros(len(t))
    for r, g, d in ((1, 0, 0.9), (1.5, -7, 0.6), (2.01, -10, 0.45), (3.02, -18, 0.3)):
        ping += db(g) * np.sin(2 * np.pi * 587.3 * r * t + 0.9 * np.exp(-t / 0.05) * np.sin(2 * np.pi * 293.7 * t)) * 10 ** (-t / d)
    ping *= np.minimum(1, t / 0.002)
    wave = shape(band(noise(n, 1000, 1.0), 250, 5000), [(0, -16), (0.35, 0), (1.2, -14), (n, -50)])
    wave = sweep_low(wave, curve([(0, 700), (0.35, 5200), (n, 500)], n)) * (0.8 + 0.2 * np.sin(phase(curve([(0, 34), (n, 12)], n))))
    under = shape(np.tanh(2 * np.sin(phase(np.full(len(t), 73.4)) + 0.8 * np.sin(phase(np.full(len(t), 146.8))))), [(0, -20), (0.1, 0), (1.2, -14), (n, -60)])
    x = layers((ping, 0), (np.roll(ping, count(0.42)) * (t > 0.42), -10), (wave, -8), (low(under, 900), -5), (from_onset(clip(340520), -20), -12), seconds=n)
    return shape(fit(outdoors(drive(x, 3), 1002, 1.4, -12, 3200, spread=0.5), n), [(0, 0), (1.4, 0), (n, -62)])


@sound("transport", ending="ogg", quality=3.5)
def transport():
    """A big transport plane comes over low."""
    n = 6.2
    plane = clip(330816, 5.2, 5.2 + n)
    x = layers((plane, 0), (low(clip(162891, 7.0, 7.0 + n), 200), -14), seconds=n)
    return shape(drive(x, 3), [(0, -14), (0.8, -6), (2.4, 0), (3.6, 0), (5.2, -10), (n, -60)])


if __name__ == "__main__":
    main()

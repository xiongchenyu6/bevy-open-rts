"""Where shots land, and what falls: hits, explosions, collapsing walls, wrecks, bodies, water."""
import numpy as np

from dsp import band, bell, count, crackle, curve, dice, drift, drive, fit, from_onset, high, layers, low, noise, outdoors, phase, RATE, shape
from kit import bang, clip, main, pack, rain, scraps, snap, sound, STONE, stones


def blast(seconds, parts, fall, seed, punch=5.0, wet=-15.0, dark=2200.0, hall=1.4):
    x = drive(snap(layers(*parts, seconds=seconds), 4, 0.006), punch)
    return shape(fit(outdoors(x, seed, hall, wet, dark, spread=0.5), seconds), fall)


@sound("hit_armour", 3)
def hit_armour(take):
    """A bullet on steel plate: a hard tick, and the plate rings for a moment."""
    n = 0.42
    strike = [bang(clip(267893), 0, n), bang(clip(148837), 0, n, 0.3), bang(clip(148838), 1, n, 0.3)][take]
    plate = from_onset(clip([326795, 326800, 326841][take], speed=[0.55, 0.42, 0.66][take]), -18)
    anvil = from_onset(clip([386114, 386106, 386103][take], speed=[0.8, 0.62, 0.7][take]), -20)
    knock = low(from_onset(clip([369119, 369082, 369110][take], speed=1.4), -20), 500)
    x = layers((shape(strike, [(0, 0), (0.03, -6), (0.2, -40)]), -3), (shape(plate, [(0, 0), (0.1, -6), (0.4, -36)]), 0),
               (shape(anvil, [(0, 0), (0.1, -10), (0.4, -40)]), -6), (shape(knock, [(0, 0), (0.12, -14), (0.3, -60)]), -7), seconds=n)
    return shape(drive(snap(x, 4), 5), [(0, 0), (0.06, 0), (0.2, -12), (n, -62)])


@sound("hit_ground", 3)
def hit_ground(take):
    """Earth is thrown up and falls back."""
    n = 0.62
    thud = low(from_onset(clip([13880, 13879, 13889][take], speed=0.85), -20), 700)
    slap = from_onset(pack(STONE % ("breaking", 1 + take)), -22)
    soil = noise(n, 300 + take, 1.5) * (1 + 0.8 * drift(n, 303 + take, 90))
    soil = shape(band(soil, 260, 5200), [(0, 0), (0.05, -5), (0.2, -15), (0.45, -30), (n, -60)])
    crumbs = rain([s[:count(0.12)] for s in stones(0.2)], n, 306 + take, 26, 0.09, 1.6, 0.9, 1.9)
    x = layers((high(thud, 70), 0), (fit(slap, 0.4), -3), (soil, -3), (crumbs, -9), seconds=n)
    return shape(drive(snap(x, 3), 4), [(0, 0), (0.1, -2), (0.35, -14), (n, -62)])


@sound("hit_energy", 3)
def hit_energy(take):
    """A pulse breaks up on a hull: a fizz that is swallowed."""
    n = 0.42
    t = np.arange(count(n)) / RATE
    hz = [(1900, 520), (2500, 640), (1500, 430)][take]
    f = hz[1] + (hz[0] - hz[1]) * np.exp(-t / 0.05)
    grain = noise(n, 320 + take)
    tone = np.sin(phase(f) + 3.0 * np.exp(-t / 0.1) * np.sin(phase(f * 1.37)) + 0.9 * band(grain, 40, 400) * 3)
    fizz = band(noise(n, 323 + take), 1800, 9000) * np.repeat(dice(326 + take).uniform(0.1, 1, 400), count(0.003))[:len(t)]
    snaps = high(crackle(n, 329 + take, curve([(0, 500), (n, 30)], n), (-22, 0)), 1200)
    pop = low(from_onset(clip([315826, 67473, 186967][take], speed=1.2), -20), 420)
    x = layers((shape(tone, [(0, 0), (0.05, -6), (0.2, -22), (n, -60)]), -4), (shape(fizz, [(0, 0), (0.06, -6), (n, -46)]), -3),
               (snaps, -9), (shape(pop, [(0, 0), (0.15, -12), (0.35, -60)]), 0), seconds=n)
    return shape(drive(snap(x, 3), 5), [(0, 0), (0.08, 0), (0.25, -14), (n, -62)])


@sound("blast_small", 3)
def blast_small(take):
    """A shell or a rocket bursts."""
    body = [bang(clip(182431), 0, 1.1), bang(clip(94185), 0, 1.1), bang(clip(186967), 0, 1.1)][take]
    crack = [clip(67473), clip(315826), clip(67470)][take]
    thump = [clip(337298), clip(182429), clip(434431)][take]
    dirt = rain([s[:count(0.15)] for s in stones(0.2)], 1.05, 340 + take, 30, 0.12, 1.5, 0.8, 1.7)
    return blast(1.05, [(body, 0), (bang(crack, 0, 0.5), -2), (low(from_onset(thump, -18), 300), 0), (dirt, -17)],
                 [(0, 0), (0.12, 0), (0.4, -9), (0.75, -24), (1.05, -62)], 343 + take, 5, -17, 2800, 0.8)


@sound("blast_mid", 3, ending="ogg")
def blast_mid(take):
    """A vehicle goes up; its plates come down."""
    n = [2.0, 2.2, 2.1][take]
    body = [clip(114046), clip(113747), clip(186965, 0.09)][take]
    crack = [clip(67470), clip(182431), clip(67473)][take]
    tear = [clip(340566, 0.11), clip(245581, 3.02, 4.6), clip(426021, 1.34)][take]
    fire = shape(low(clip(186932, 0.45, 2.6), 2500), [(0, -30), (0.25, 0), (n, -20)])
    junk = rain(scraps(), n, 350 + take, 13, 0.28, 1.3, 0.6, 1.2)
    return blast(n, [(from_onset(body, -20), 0), (bang(crack, 0, 0.5), -2), (from_onset(tear, -20), -9, 0.03), (fire, -9), (junk, -14)],
                 [(0, 0), (0.25, 0), (0.8, -9), (1.4, -20), (n, -62)], 353 + take, 5, -15, 2400, 1.3)


@sound("blast_big", 3, ending="ogg")
def blast_big(take):
    """A building or a very large machine."""
    n = [3.2, 3.4, 3.0][take]
    body = [clip(114047), clip(113746), clip(114050)][take]
    second = [clip(265623, 0.62), clip(418970), clip(114049)][take]
    crack = [clip(182429), clip(94185), clip(337298)][take]
    sub = [clip(434426, speed=0.8), clip(434425, speed=0.85), clip(258195, speed=0.8)][take]
    junk = rain(scraps() + stones(), n, 360 + take, 26, 0.4, 1.3, 0.45, 1.0)
    return blast(n, [(from_onset(body, -20), 0), (from_onset(second, -18), -4, [0.16, 0.11, 0.21][take]), (from_onset(crack, -20), -2),
                     (low(from_onset(sub, -18), 160), 0), (junk, -15)],
                 [(0, 0), (0.5, 0), (1.3, -8), (2.2, -20), (n, -62)], 363 + take, 5, -13, 2000, 2.0)


@sound("blast_huge", 2, ending="ogg")
def blast_huge(take):
    """The superweapon: the flash, the wave, a rumble that will not end."""
    n = [5.6, 5.2][take]
    body = [clip(366088), clip(110818, 0.15)][take]
    second = [clip(114047, speed=0.75), clip(113746, speed=0.7)][take]
    sub = [clip(258195, speed=0.6), clip(434430, speed=0.62)][take]
    crack = [clip(191583, 2.0), clip(47252)][take]
    roll = [clip(366086, 0.5, 7.0), clip(243778, 0.4, 7.0)][take]
    wind = shape(band(noise(n, 370 + take, 3.0), 60, 1400) * (1 + 0.5 * drift(n, 372 + take, 7)), [(0, -20), (0.5, 0), (2.0, -4), (n, -40)])
    junk = rain(stones() + scraps(), n, 374 + take, 40, 0.8, 1.2, 0.4, 0.9)
    return blast(n, [(from_onset(body, -18), 0), (from_onset(second, -18), -2, 0.05), (low(from_onset(sub, -18), 120), 2), (from_onset(crack, -18), -3),
                     (low(roll, 1500), -7, 0.7), (wind, -10), (junk, -17)],
                 [(0, 0), (1.0, 0), (2.4, -7), (4.0, -18), (n, -62)], 376 + take, 6, -11, 1700, 3.0)


@sound("collapse", 3, ending="ogg")
def collapse(take):
    """Walls and girders come down."""
    n = [2.6, 2.9, 2.5][take]
    rubble = [clip(366086, 1.0, 4.2), clip(132929, 2.3, 5.6), clip(366086, 4.2, 7.4)][take]
    break_ = [clip(321143), clip(245581, 3.0, 6.0), clip(321143, speed=0.75)][take]
    beam = [clip(406197, 0.09), clip(209772, 0.22), clip(340566, 0.11, speed=0.6)][take]
    fall = rain(stones(), n, 380 + take, 70, 0.0, 1.0, 0.45, 1.1) + 0.7 * rain(scraps(), n, 384 + take, 16, 0.1, 1.1, 0.5, 0.9)
    thuds = rain([low(from_onset(clip(k), -20), 260) for k in (13880, 369110, 136727)], n, 388 + take, 9, 0.0, 1.0, 0.6, 1.0)
    dust = shape(band(noise(n, 392 + take, 2.0), 300, 3500), [(0, -30), (0.5, -4), (1.4, 0), (n, -34)])
    x = layers((low(rubble, 5000), -2), (from_onset(break_, -20), -5), (from_onset(beam, -20), -8, 0.06), (fall, 0), (thuds, 0), (dust, -14), seconds=n)
    return shape(fit(outdoors(drive(x, 5), 396 + take, 1.0, -18, 2200), n), [(0, 0), (1.2, -1), (1.9, -12), (n, -62)])


@sound("crash", 2, ending="ogg")
def crash(take):
    """An aircraft hits the ground and slides."""
    n = 2.4
    hit = [clip(426021, 1.34), clip(346299, 2.40, 6.0)][take]
    tear = [clip(245581, 3.0, 6.0), clip(340566, 0.11, speed=0.7)][take]
    thud = low(from_onset(clip([113747, 186965][take]), -18), 400)
    slide = shape(low(clip(340521, 1.0 + take, 4.0 + take, speed=0.6), 3800), [(0, -30), (0.25, 0), (1.3, -8), (n, -40)])
    junk = rain(scraps(), n, 400 + take, 18, 0.2, 1.2, 0.55, 1.1)
    return blast(n, [(from_onset(hit, -18), 0), (from_onset(tear, -18), -5, 0.09), (thud, 0), (slide, -13), (junk, -9)],
                 [(0, 0), (0.6, 0), (1.4, -10), (n, -62)], 404 + take, 5, -17, 2400, 1.2)


@sound("down", 3)
def down(take):
    """A soldier falls: knees, then the body with its gear."""
    n = 0.62
    gear = clip(396429, [0.02, 0.35, 0.72][take], [0.32, 0.66, 1.05][take])
    knees = band(bang(clip([346694, 346693, 346692][take]), 0, 0.4, 0.2, -10), 110, 1500)
    body = band(bang(clip([346695, 346692, 346693][take]), 0, 0.5, 0.2, -10), 80, 4000)
    earth = clip(395564, [3.57, 4.33, 5.35][take], [3.9, 4.66, 5.7][take])
    buckle = pack(f"100-cc0-metal-and-wood-sfx/keys_0{2 + take}.ogg")
    x = layers((knees, -4), (band(gear, 250, 5000), -12, 0.04), (body, 0, 0.13), (band(earth, 150, 5000), -4, 0.13), (fit(high(from_onset(buckle, -20), 700), 0.3), -17, 0.17), seconds=n)
    return shape(drive(bell(x, 700, 4, 0.7), 4), [(0, 0), (0.35, 0), (0.5, -14), (n, -62)])


@sound("splash", 2, ending="ogg")
def splash(take):
    """A shell goes into the water: the slap, the column, what falls back."""
    n = 1.4
    slap = [clip(404829), clip(398032, 0.16)][take]
    column = [clip(9508, speed=0.85), clip(212143, speed=0.8)][take]
    back = [clip(316589, speed=0.9), clip(316596, speed=0.85)][take]
    drops = pack(f"40-cc0-water-splash-slime-sfx/splash_{['04', '11'][take]}.ogg", speed=0.8)
    spray = shape(band(noise(n, 420 + take, 1.0), 900, 8000) * (1 + 0.6 * drift(n, 422 + take, 60)), [(0, -8), (0.05, 0), (0.3, -10), (0.9, -30), (n, -60)])
    plunge = shape(low(from_onset(clip([337298, 434431][take]), -18), 220), [(0, 0), (0.2, -8), (0.5, -60)])
    x = layers((from_onset(slap, -20), -3), (from_onset(column, -24), 0), (from_onset(back, -24), -5, 0.22), (from_onset(drops, -24), -6, 0.4), (spray, -13),
               (plunge, -11), seconds=n)
    return shape(drive(x, 3), [(0, 0), (0.5, 0), (1.0, -12), (n, -62)])


if __name__ == "__main__":
    main()

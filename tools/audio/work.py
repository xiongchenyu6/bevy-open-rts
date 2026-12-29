"""Building, mining, power, crates."""
import numpy as np

from dsp import (band, bell, count, curve, db, drive, endless, fit, from_onset, high, layers, loop, low, noise, outdoors, phase, ring, room, shape,
                 sweep_low, unit)
from kit import arc_weld, clip, hiss, main, note, pack, rain, servo, snap, sound, stones


@sound("place", 3, ending="ogg")
def place(take):
    """A building site is set down: a steel frame lands, clamps lock, air."""
    n = 1.2
    slam = [clip(340632), clip(209772, 0.22), clip(406197, 0.09)][take]
    weight = [clip(136727), clip(340712), clip(340713)][take]
    lock = [clip(340520), clip(48980, 0.04), clip(340636)][take]
    clamp = clip([340709, 369924, 340709][take], [0.16, 2.26, 1.53][take], [0.7, 2.7, 2.1][take])
    x = layers((from_onset(slam, -20), 0), (shape(band(from_onset(weight, -20), 90, 1800), [(0, 0), (0.25, -10), (0.7, -40)]), -7),
               (from_onset(clamp, -20), -4, [0.21, 0.17, 0.25][take]), (from_onset(lock, -20), -7, [0.36, 0.33, 0.41][take]),
               (servo(0.45, 240 + 40 * take, 150, 600 + take), -20, 0.05), (hiss(0.55, 603 + take), -15, 0.42), seconds=n)
    return shape(fit(outdoors(drive(snap(x, 3), 4), 606 + take, 0.6, -23, 2600), n), [(0, 0), (0.55, 0), (0.95, -14), (n, -62)])


def around(parts, n):
    """Lays sounds into a ring: what is longer than the loop goes on at its start."""
    out = np.zeros(count(n))
    for x, gain, at in parts:
        out[(count(at) + np.arange(len(x))) % len(out)] += unit(x) * db(gain)
    return out


@sound("build_loop", kind="loop", ending="ogg")
def build():
    """A site at work: hammers, a compressed-air wrench, welding."""
    n = 5.4
    blows, two = clip(180135, 2.63, 3.6), clip(180135, 0.92, 1.5, speed=0.9)
    wrench, short = clip(383887, 1.68, 2.62), clip(383887, 0.78, 1.25)
    sparks = clip(396240, 0.76, 1.9)
    parts = [(blows, -3, 0.25), (two, -5, 3.35), (blows, -7, 4.05), (wrench, -5, 1.45), (short, -7, 4.85), (sparks, -8, 2.35)]
    parts += [(arc_weld(1.0, 620, [(0.0, 0.42), (0.5, 0.95)]), -10, 2.4), (hiss(0.5, 630), -17, 1.28)]
    ground = loop(band(noise(n + 1.2, 631, 3.0), 70, 700), n, 1.0)
    return endless(around(parts, n) + unit(ground) * db(-24), lambda y: drive(outdoors(y, 632, 0.5, -20, 2600)[:len(y)], 3))


@sound("repair_loop", kind="loop", ending="ogg")
def repair():
    """Smaller work: a torch, a wrench, a few blows with a light hammer."""
    n = 4.2
    blows = [clip(180135, a, a + 0.36, speed=1.3) for a in (0.93, 1.23, 2.64)]
    wrench, sparks = clip(383887, 6.43, 7.0, speed=1.2), clip(396240, 0.76, 1.9)
    parts = [(arc_weld(1.0, 640, [(0, 0.34), (0.42, 0.95)]), -4, 0.15), (arc_weld(1.1, 644, [(0, 0.7), (0.8, 1.05)]), -5, 2.2), (sparks, -4, 0.6), (sparks, -7, 2.7)]
    parts += [(wrench, -6, 1.42), (blows[0], -9, 3.36), (blows[1], -8, 3.57), (blows[2], -11, 3.95), (clip(386203), -9, 2.0)]
    ground = loop(band(noise(n + 1.2, 652, 3.0), 80, 900), n, 1.0)
    return endless(around(parts, n) + unit(ground) * db(-24), lambda y: drive(y, 3))


@sound("ore", 3)
def ore(take):
    """The loader bites into the rock."""
    n = 0.62
    bucket = from_onset(clip([340712, 340713, 340495][take]), -20)
    rock = from_onset(pack(f"75-cc0-breaking-falling-hit-sfx/bfh1_rock_breaking_0{1 + take}.ogg", speed=0.8), -22)
    crumbs = rain([s[:count(0.18)] for s in stones(0.25)], n, 660 + take, 34, 0.03, 1.3, 0.6, 1.4)
    x = layers((rock, 0), (shape(bucket, [(0, 0), (0.15, -10), (0.45, -40)]), -4), (crumbs, -5), seconds=n)
    return shape(drive(snap(x, 2), 4), [(0, 0), (0.3, -2), (n, -62)])


@sound("unload", 2, ending="ogg")
def unload(take):
    """Ore pours into a steel hopper."""
    n = 1.3
    rocks = [clip(204110, 2.52, 3.6, speed=0.72), clip(204110, 1.36, 2.7, speed=0.85)][take]
    coal = from_onset(clip(386145, speed=[0.7, 0.8][take]), -20)
    pour = rain([s[:count(0.2)] for s in stones(0.25)], n, 670 + take, 170, 0.0, 1.05, 0.5, 1.5)
    wall = ring(high(rocks, 200) * 0.05, [[164, 287, 431, 690], [148, 262, 398, 640]][take], [0.2, 0.16, 0.12, 0.08], [0, -2, -5, -8])
    door = from_onset(clip([340636, 340520][take], speed=0.6), -20)
    x = layers((rocks, 0), (coal, -3), (pour, -4), (wall, -12), (door, -8), seconds=n)
    return shape(drive(x, 4), [(0, 0), (0.75, -2), (n, -62)])


@sound("gate", 2, ending="ogg")
def gate(take):
    """The door of a factory runs on its rail and slams shut."""
    n = 1.3
    rail = [clip(383828, 2.24, 3.0), bell(high(clip(208718, 4.0, 4.9), 110), 900, 9, 0.6)][take]
    stop = [clip(369924, 3.86, 4.6), clip(369924, 2.26, 3.2, speed=0.8)][take]
    bolt = from_onset(clip([340632, 406197][take]), -20)
    drive_ = shape(servo(0.75, [130, 170][take], [180, 120][take], 680 + take, 9), [(0, 0), (0.75, -4)])
    x = layers((shape(from_onset(rail, -20), [(0, 0), (0.7, -1), (0.78, -30)]), 0), (drive_, -13), (from_onset(stop, -20), 0, 0.70), (bolt, -5, 0.71),
               (hiss(0.4, 683 + take), -17, 0.78), seconds=n)
    return shape(drive(x, 4), [(0, -2), (0.7, 0), (1.0, -8), (n, -62)])


@sound("power_down", kind="sign", ending="ogg")
def power_down():
    """Breakers fall, the hum of the base sinks."""
    n = 1.9
    motor = fit(clip(186938, 0.0, 4.4, speed=2.3), n)
    f = curve([(0, 118), (0.25, 110), (1.5, 34), (n, 28)], n)
    hum = np.tanh(2.5 * np.sin(phase(f)) + 1.0 * np.sin(phase(f * 2.01)) + 0.6 * np.sin(phase(f * 3)))
    hum = shape(sweep_low(hum, curve([(0, 2200), (1.5, 240), (n, 160)], n)), [(0, 0), (0.9, -4), (n, -50)])
    relay = from_onset(clip(48980, 0.04), -20)
    x = layers((relay, 0), (hum, -4), (motor, -7), (from_onset(clip(340520), -20), -9, 0.13), (note([146.8, 110], 0.7, 0.3), -8, 0.10), seconds=n)
    return shape(drive(high(bell(x, 420, 9, 0.5), 60), 6), [(0, 0), (1.0, -4), (n, -62)])


@sound("power_up", kind="sign", ending="ogg")
def power_up():
    """A breaker closes, the hum rises and holds for a moment."""
    n = 1.7
    f = curve([(0, 40), (0.7, 116), (n, 120)], n)
    hum = np.tanh(2.5 * np.sin(phase(f)) + 1.0 * np.sin(phase(f * 2.01)) + 0.6 * np.sin(phase(f * 3)))
    hum = shape(sweep_low(hum, curve([(0, 200), (0.7, 2400), (n, 900)], n)), [(0, -14), (0.6, 0), (1.1, -8), (n, -50)])
    motor = fit(clip(186962, 0.5, 5.0, speed=2.6), n)
    x = layers((from_onset(clip(340520), -20), -3), (hum, -2), (motor, -9), (from_onset(clip(48980, 0.04), -20), -5, 0.55),
               (note([146.8, 220], 0.8, 0.35), -8, 0.60), seconds=n)
    return shape(drive(high(bell(x, 420, 9, 0.5), 60), 6), [(0, 0), (1.0, -3), (n, -62)])


@sound("crate", kind="sign", ending="ogg")
def crate():
    """Latches, a lid, something good inside."""
    n = 0.95
    x = layers((from_onset(clip(340636), -20), -4), (from_onset(clip(340520), -20), -5, 0.09), (from_onset(clip(361823, 0.0, 0.9), -20), 0, 0.17),
               (note([293.7, 440], 0.55, 0.16), -5, 0.26), (note([440, 587.3], 0.55, 0.22), -5, 0.38), seconds=n)
    return shape(room(x, 690, 0.15, -20)[:count(n)], [(0, 0), (0.6, 0), (n, -62)])


@sound("sold", kind="sign", ending="ogg")
def sold():
    """A building is folded up and taken away."""
    n = 0.95
    x = layers((servo(0.5, 330, 150, 692), -9), (from_onset(clip(340632), -20), -3), (from_onset(clip(48980, 0.04), -20), -1, 0.42),
               (note([440, 220], 0.45, 0.14), -6, 0.10), (note([293.7, 146.8], 0.5, 0.2), -5, 0.24), (hiss(0.35, 694), -17, 0.45), seconds=n)
    return shape(room(x, 695, 0.15, -20)[:count(n)], [(0, 0), (0.55, 0), (n, -62)])


@sound("captured", kind="sign", ending="ogg")
def captured():
    """The house changes hands: a bolt, a drum, three notes up."""
    n = 1.15
    x = layers((from_onset(clip(48980, 0.04), -20), -3), (low(from_onset(clip(369119), -20), 400), 0, 0.05), (note([146.8, 293.7], 0.5, 0.18), -4, 0.10),
               (note([220, 440], 0.5, 0.18), -4, 0.24), (note([293.7, 587.3], 0.7, 0.3), -3, 0.38), seconds=n)
    return shape(room(x, 697, 0.2, -18)[:count(n)], [(0, 0), (0.7, 0), (n, -62)])


if __name__ == "__main__":
    main()

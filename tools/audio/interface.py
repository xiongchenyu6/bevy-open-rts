"""The console of the commander: switches and relays, with one small set of notes (D, A, E), dry and warm."""
import numpy as np

from dsp import band, count, curve, db, drift, drive, ends, fit, from_onset, high, layers, low, noise, phase, RATE, ring, room, shape
from kit import clip, main, note, pack, sound

D3, A3, D4, E4, A4, D5, E5, A5 = 146.8, 220.0, 293.7, 329.6, 440.0, 587.3, 659.3, 880.0


def switch(name, seconds=0.12, bright=6500, start=-26):
    """A recorded switch, cut to its click."""
    x = clip(name) if isinstance(name, int) else pack(name)
    x = fit(from_onset(low(high(x, 90), bright), start), seconds)
    return ends(x, 0.0003, seconds / 3)


CLICK = "16-button-clicks/%s.mp3.flac"
RELAY = "click-car-blinker/%s.wav"
LIGHT = "sfx-circuit-breaker/switch %s.wav"


def panel(parts, seconds, fall):
    x = layers(*parts, seconds=seconds)
    return shape(drive(x, 2), fall)


@sound("ui_hover", kind="sign")
def hover():
    x = switch(CLICK % "Clic05", 0.05, 4500)
    return panel([(x, 0), (note(A4, 0.05, 0.03), -9)], 0.055, [(0, 0), (0.02, -8), (0.055, -62)])


@sound("ui_press", 2, kind="sign")
def press(take):
    x = switch(RELAY % ["j1987 blinkers click1", "j1987 blinkers click3"][take], 0.09)
    return panel([(x, 0), (switch(CLICK % ["button02", "button04"][take], 0.09), -4, 0.004), (note([D4, E4][take], 0.12, 0.05), -5)], 0.13, [(0, 0), (0.06, -6), (0.13, -62)])


@sound("ui_open", kind="sign")
def open_():
    slide = shape(band(noise(0.2, 700, 1.0), 500, 4200), [(0, -14), (0.06, 0), (0.18, -30), (0.2, -60)])
    return panel([(switch(RELAY % "j1987 blinkers click2", 0.1), -1), (slide, -13), (note(D4, 0.2, 0.09), -5), (note(A4, 0.2, 0.09), -5, 0.06)], 0.27,
                 [(0, 0), (0.14, -3), (0.27, -62)])


@sound("ui_close", kind="sign")
def close():
    slide = shape(band(noise(0.16, 701, 1.0), 400, 3200), [(0, 0), (0.12, -20), (0.16, -60)])
    return panel([(slide, -14), (note(A4, 0.15, 0.07), -6), (note(D4, 0.18, 0.08), -5, 0.05), (switch(RELAY % "j1987 blinkers click4", 0.1), 0, 0.07)], 0.25,
                 [(0, 0), (0.14, -3), (0.25, -62)])


@sound("ui_error", kind="sign")
def error():
    """A relay that does not catch, a low growl twice."""
    def growl(hz):
        t = np.arange(count(0.13)) / RATE
        x = np.tanh(3 * np.sin(2 * np.pi * hz * t) + 1.5 * np.sin(2 * np.pi * hz * 1.06 * t))
        return shape(low(x, 1500), [(0, -8), (0.008, 0), (0.1, -3), (0.13, -60)])
    return panel([(switch(LIGHT % "off", 0.12), -3), (growl(110), 0, 0.01), (growl(103.8), 0, 0.17), (switch(LIGHT % "on", 0.1), -8, 0.165)], 0.34, [(0, 0), (0.28, 0), (0.34, -62)])


@sound("select", 2, kind="sign")
def select(take):
    x = switch(CLICK % ["Clic03", "Clic07"][take], 0.07)
    return panel([(x, 0), (note([A4, E4][take], 0.14, 0.06), -2), (note([D5, A4][take], 0.1, 0.05), -7, 0.028)], 0.16, [(0, 0), (0.08, -4), (0.16, -62)])


@sound("order", 3, kind="sign")
def order(take):
    """Go there: a key and two short notes."""
    a, b = [(D4, A4), (A3, E4), (E4, D4 * 2)][take]
    x = switch(RELAY % f"morgantj turnsignal click{1 + take % 2}", 0.08)
    return panel([(x, -2), (note(a, 0.12, 0.06), 0), (note(b, 0.16, 0.075), -1, 0.065)], 0.23, [(0, 0), (0.14, -2), (0.23, -62)])


@sound("attack", 2, kind="sign")
def attack(take):
    """Strike: harder, lower, a bolt that is pulled."""
    bolt = from_onset(pack("100-cc0-metal-and-wood-sfx/lock_open_01.ogg") if take else clip(340520), -22)
    a, b = [(D3, D4), (A3 / 2 * 1.335, A3)][take]
    return panel([(fit(bolt, 0.16), -1), (drive(note(a, 0.2, 0.1), 8), 0, 0.01), (drive(note(b, 0.18, 0.07), 8), -4, 0.08)], 0.28, [(0, 0), (0.17, -2), (0.28, -62)])


@sound("rally", kind="sign")
def rally():
    """The flag is planted."""
    return panel([(switch(CLICK % "button05", 0.1), 0), (note(D4, 0.15, 0.07), -2), (note(A4, 0.15, 0.07), -3, 0.075), (note(D5, 0.25, 0.12), -3, 0.15)], 0.42,
                 [(0, 0), (0.25, -2), (0.42, -62)])


@sound("training", kind="sign")
def training():
    """An order goes in: a card is drawn through the reader."""
    ticks = high(ring(np.eye(1, count(0.02))[0], [1500, 2300], [0.02, 0.012], [0, -3]), 700)
    row = layers(*[(ticks, -2 * i % 5 - 4, 0.018 * i) for i in range(7)])
    return panel([(switch(LIGHT % "on", 0.12), 0), (row, -11, 0.05), (note(A3, 0.18, 0.08), -3, 0.03), (note(E4, 0.2, 0.1), -4, 0.13)], 0.36, [(0, 0), (0.2, -2), (0.36, -62)])


@sound("ready", kind="sign")
def ready():
    return panel([(switch(LIGHT % "off", 0.12), -2), (note([D4, A3], 0.3, 0.13), -1, 0.01), (note([A4, D4], 0.4, 0.2), 0, 0.13)], 0.58, [(0, 0), (0.35, -3), (0.58, -62)])


@sound("promoted", kind="sign", ending="ogg")
def promoted():
    """Metal on cloth, three notes up."""
    pin = high(from_onset(clip(96134), -22), 500)
    return panel([(fit(pin, 0.2), -9), (note([D4, A3], 0.25, 0.1), -2), (note([A4, D4], 0.3, 0.12), -2, 0.11), (note([D5, A4], 0.6, 0.3), 0, 0.22)], 0.85,
                 [(0, 0), (0.5, -3), (0.85, -62)])


@sound("alert", kind="sign")
def alert():
    """Something of ours is hit: two rough horn blows, not to be missed."""
    def horn(seconds, hz):
        t = np.arange(count(seconds)) / RATE
        x = np.tanh(3.5 * np.sin(2 * np.pi * hz * t + 1.2 * np.sin(2 * np.pi * hz * t)) + 1.4 * np.sin(2 * np.pi * hz * 1.498 * t))
        x *= 0.8 + 0.2 * np.sin(2 * np.pi * 31 * t)
        return shape(band(x, 180, 3200), [(0, -20), (0.012, 0), (seconds - 0.04, -2), (seconds, -60)])
    return panel([(switch(LIGHT % "on", 0.12), -4), (horn(0.2, A3), 0, 0.004), (horn(0.3, A3), 0, 0.27)], 0.6, [(0, 0), (0.5, 0), (0.6, -62)])


@sound("power_ready", kind="sign", ending="ogg")
def power_ready():
    """A heavy key turns, the board lights up."""
    lamp = shape(low(np.tanh(2 * np.sin(phase(curve([(0, 90), (0.4, 147), (0.9, 147)], 0.9)))), 900), [(0, -20), (0.3, 0), (0.5, -6), (0.9, -60)])
    return panel([(from_onset(clip(48980, 0.04), -20), -4), (lamp, -5), (note([A3, D3], 0.4, 0.2), -2, 0.08), (note([E4, A3], 0.4, 0.2), -2, 0.2), (note([A4, D4], 0.6, 0.3), 0, 0.32)], 0.95,
                 [(0, 0), (0.6, -3), (0.95, -62)])


@sound("message", kind="sign")
def message():
    return panel([(switch(CLICK % "Clic09", 0.07), -4), (note(E4, 0.1, 0.05), -1), (note(A4, 0.18, 0.08), 0, 0.07)], 0.27, [(0, 0), (0.15, -2), (0.27, -62)])


@sound("start", kind="sign", ending="ogg")
def start():
    """The battle begins: a drum, a low brass chord, the board comes alive."""
    n = 2.4
    drum = [low(from_onset(clip(369394), -20), 900), low(from_onset(clip(369082), -20), 500)]
    t = np.arange(count(n)) / RATE
    brass = np.zeros(len(t))
    for i, (hz, g) in enumerate([(73.4, 0), (110, -3), (146.8, -3), (220, -8)]):
        wob = 1 + 0.002 * drift(n, 720 + i, 6)
        push = 0.4 + 2.6 * np.minimum(1, t / 0.12) * np.exp(-t / 0.9)
        p = phase(hz * wob * np.ones(len(t)))
        brass += db(g) * np.sin(p + push * np.sin(p + 0.3 * i))
    brass = shape(low(drive(brass, 5), 2600), [(0, -30), (0.09, 0), (0.7, -4), (1.6, -20), (n, -62)])
    x = layers((drum[0], 0), (drum[1], -2), (brass, -1, 0.02), (from_onset(clip(48980, 0.04), -20), -9, 0.01), (drum[0], -5, 0.36),
               (note([293.7, 220], 0.6, 0.25), -10, 0.40), (note([440, 293.7], 0.9, 0.4), -9, 0.52), seconds=n)
    return shape(fit(room(drive(x, 3), 725, 0.9, -15, 2500), n), [(0, 0), (1.2, -3), (n, -62)])


if __name__ == "__main__":
    main()

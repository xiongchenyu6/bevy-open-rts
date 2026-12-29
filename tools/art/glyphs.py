"""Draws the signs of the interface: python tools/art/glyphs.py <repo> <out.png>

One sign for each name of `Glyph` in src/ui/glyphs.rs, in that order. They are drawn in white on a
field of 100 by 100 (y goes down) and tinted by the game. Lines are `W` wide."""

import math
import re
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

CELL = 96
MARGIN = 7
IN_A_ROW = 12
FINE = 8
W = 10


class Pen:
    def __init__(self, font):
        self.font = font
        self.image = Image.new("L", (CELL * FINE, CELL * FINE), 0)
        self.draw = ImageDraw.Draw(self.image)
        self.scale = (CELL - 2 * MARGIN) * FINE / 100

    def at(self, x, y):
        return (MARGIN * FINE + x * self.scale, MARGIN * FINE + y * self.scale)

    def area(self, points, ink=255):
        self.draw.polygon([self.at(*p) for p in points], fill=ink)

    def disc(self, x, y, r, ink=255):
        (a, b), (c, d) = self.at(x - r, y - r), self.at(x + r, y + r)
        self.draw.ellipse((a, b, c, d), fill=ink)

    def oval(self, x, y, rx, ry, ink=255):
        (a, b), (c, d) = self.at(x - rx, y - ry), self.at(x + rx, y + ry)
        self.draw.ellipse((a, b, c, d), fill=ink)

    def line(self, points, width=W, ink=255, round_ends=True):
        for (ax, ay), (bx, by) in zip(points, points[1:]):
            length = math.hypot(bx - ax, by - ay) or 1
            nx, ny = (by - ay) / length * width / 2, (ax - bx) / length * width / 2
            self.area([(ax + nx, ay + ny), (bx + nx, by + ny), (bx - nx, by - ny), (ax - nx, ay - ny)], ink)
        inner = points if round_ends else points[1:-1]
        for x, y in inner:
            self.disc(x, y, width / 2, ink)

    def arc(self, x, y, r, start, end, width=W, ink=255, round_ends=False):
        """Degrees, clockwise from the right."""
        steps = max(8, int(abs(end - start) / 4))
        points = [
            (x + r * math.cos(math.radians(start + (end - start) * i / steps)),
             y + r * math.sin(math.radians(start + (end - start) * i / steps)))
            for i in range(steps + 1)
        ]
        self.line(points, width, ink, round_ends)

    def ring(self, x, y, r, width=W, ink=255):
        self.disc(x, y, r + width / 2, ink)
        self.disc(x, y, r - width / 2, 0 if ink else 255)

    def box(self, x0, y0, x1, y1, r=3, ink=255):
        (a, b), (c, d) = self.at(x0, y0), self.at(x1, y1)
        self.draw.rounded_rectangle((a, b, c, d), radius=r * self.scale, fill=ink)

    def frame(self, x0, y0, x1, y1, width=W, r=4):
        self.box(x0, y0, x1, y1, r)
        self.box(x0 + width, y0 + width, x1 - width, y1 - width, max(r - width / 2, 1), 0)

    def head(self, x, y, angle, size=26, ink=255):
        """An arrow head with its tip at x, y."""
        a = math.radians(angle)
        def turn(along, aside):
            return (x + along * math.cos(a) - aside * math.sin(a), y + along * math.sin(a) + aside * math.cos(a))
        self.area([(x, y), turn(-size, size * 0.62), turn(-size, -size * 0.62)], ink)

    def text(self, x, y, text, size, ink=255):
        font = ImageFont.truetype(self.font, int(size * self.scale))
        self.draw.text(self.at(x, y), text, font=font, fill=ink, anchor="mm")

    def turned(self, angle, painter):
        """Paints on a sheet that is turned about the middle of the field, and adds it."""
        other = Pen(self.font)
        painter(other)
        sheet = other.image.rotate(angle, Image.BICUBIC, center=other.at(50, 50))
        self.image.paste(255, mask=sheet)
        self.draw = ImageDraw.Draw(self.image)

    def cut(self, painter):
        """Takes away what the painter draws."""
        other = Pen(self.font)
        painter(other)
        self.image.paste(0, mask=other.image)
        self.draw = ImageDraw.Draw(self.image)


def star(x, y, outer, inner, points, turn=-90):
    return [
        (x + (outer if i % 2 == 0 else inner) * math.cos(math.radians(turn + i * 180 / points)),
         y + (outer if i % 2 == 0 else inner) * math.sin(math.radians(turn + i * 180 / points)))
        for i in range(points * 2)
    ]


BOLT = [(59, 2), (20, 56), (45, 56), (37, 98), (80, 40), (54, 40), (68, 2)]
SHIELD = [(50, 4), (86, 16), (86, 48), (78, 70), (50, 96), (22, 70), (14, 48), (14, 16)]


def moved(points, scale, x, y):
    return [(px * scale + x, py * scale + y) for px, py in points]


# Stores and numbers.

def ore(p):
    p.area([(30, 44), (46, 14), (66, 20), (76, 42), (58, 54), (40, 54)])
    p.area([(4, 86), (10, 60), (32, 52), (47, 64), (45, 88), (20, 92)])
    p.area([(53, 89), (53, 63), (76, 51), (95, 64), (97, 86), (78, 93)])
    p.line([(46, 14), (50, 34), (40, 54)], 4, 0, False)
    p.line([(10, 60), (28, 70), (45, 88)], 4, 0, False)
    p.line([(95, 64), (74, 70), (53, 89)], 4, 0, False)


def crystal(p):
    p.area([(50, 2), (66, 24), (61, 92), (39, 92), (34, 24)])
    p.area([(18, 36), (30, 50), (34, 92), (14, 92), (5, 54)])
    p.area([(84, 26), (96, 46), (86, 92), (66, 92), (71, 42)])
    p.line([(50, 2), (45, 28), (48, 92)], 4, 0, False)
    p.line([(18, 36), (18, 56), (24, 92)], 4, 0, False)
    p.line([(84, 26), (82, 48), (75, 92)], 4, 0, False)


def energy(p):
    p.area(BOLT)


def tank(p, x=0, y=0, s=1.0):
    def m(points):
        return moved(points, s, x, y)
    p.area(m([(26, 44), (32, 26), (60, 26), (66, 34), (98, 30), (98, 39), (66, 44)]))
    p.area(m([(8, 50), (84, 48), (92, 60), (4, 60)]))
    p.area(m([(2, 65), (94, 65), (96, 72), (84, 86), (14, 86), (0, 72)]))
    for i in range(4):
        cx, cy = m([(21 + i * 18.5, 75.5)])[0]
        p.disc(cx, cy, 5.2 * s, 0)


def army(p):
    tank(p, 1, -5)


def clock(p):
    p.ring(50, 50, 40, 11)
    p.line([(50, 25), (50, 52), (68, 62)], 9)


def damage(p):
    p.area(star(50, 50, 50, 22, 8, -80))
    p.area(star(50, 50, 17, 8, 6), 0)


def armour(p):
    p.area(SHIELD)
    p.area(moved(SHIELD, 0.72, 14, 13), 0)
    p.area(moved(SHIELD, 0.50, 25, 24))


def reach(p):
    p.ring(50, 50, 31, 9)
    for x, y in ((0, -1), (0, 1), (-1, 0), (1, 0)):
        p.line([(50 + x * 22, 50 + y * 22), (50 + x * 45, 50 + y * 45)], 9)
    p.disc(50, 50, 6)


def speed(p):
    for x in (4, 34, 64):
        p.area([(x, 18), (x + 14, 18), (x + 34, 50), (x + 14, 82), (x, 82), (x + 18, 50)])


def health(p):
    p.box(36, 6, 64, 94, 5)
    p.box(6, 36, 94, 64, 5)


# Orders.

def move(p):
    p.line([(8, 50), (60, 50)], 18, round_ends=False)
    p.head(96, 50, 0, 46)


def attack_move(p):
    p.ring(66, 34, 23, 8)
    for x, y in ((0, -1), (0, 1), (-1, 0), (1, 0)):
        p.line([(66 + x * 15, 34 + y * 15), (66 + x * 33, 34 + y * 33)], 8)
    p.line([(9, 91), (28, 72)], 12)
    p.head(46, 54, -45, 30)


def stop(p):
    k = 27
    p.area([(k, 3), (100 - k, 3), (97, k), (97, 100 - k), (100 - k, 97), (k, 97), (3, 100 - k), (3, k)])
    k = 33
    p.area([(k, 13), (100 - k, 13), (87, k), (87, 100 - k), (100 - k, 87), (k, 87), (13, 100 - k), (13, k)], 0)
    p.box(33, 33, 67, 67, 3)


def hold(p):
    p.ring(50, 15, 9, 8)
    p.line([(50, 24), (50, 88)], 11)
    p.line([(28, 38), (72, 38)], 10)
    p.arc(50, 52, 37, 12, 168, 11)
    p.head(8, 48, -118, 22)
    p.head(92, 48, -62, 22)


def patrol(p):
    p.line([(6, 31), (66, 31)], 13, round_ends=False)
    p.head(97, 31, 0, 34)
    p.line([(94, 69), (34, 69)], 13, round_ends=False)
    p.head(3, 69, 180, 34)


def follow(p):
    p.disc(80, 50, 16)
    p.line([(4, 50), (22, 50)], 13, round_ends=False)
    p.head(58, 50, 0, 32)


def scatter(p):
    p.disc(50, 50, 9)
    for angle in (45, 135, 225, 315):
        a = math.radians(angle)
        p.line([(50 + 20 * math.cos(a), 50 + 20 * math.sin(a)), (50 + 42 * math.cos(a), 50 + 42 * math.sin(a))], 11)
        p.head(50 + 64 * math.cos(a), 50 + 64 * math.sin(a), angle, 28)


def repair(p):
    p.line([(17, 83), (66, 34)], 20)
    p.disc(70, 30, 27)
    p.area([(70, 30), (78, -8), (108, 22), (84, 30)], 0)
    p.area([(63, 19), (81, 37), (112, 6), (94, -12)], 0)
    p.disc(19, 81, 5, 0)


def sell(p):
    p.ring(50, 50, 42, 10)
    p.text(50, 49, "$", 70)


def flag(p):
    p.line([(22, 6), (22, 94)], 11)
    p.area([(27, 8), (92, 20), (72, 36), (92, 56), (27, 56)])


def rally(p):
    flag(p)


def rally_attack(p):
    flag(p)
    p.area(star(51, 33, 17, 8, 6), 0)


def build(p):
    p.area([(6, 94), (6, 48), (30, 32), (30, 48), (54, 32), (54, 48), (66, 48), (68, 6), (86, 6), (90, 48), (94, 48), (94, 94)])
    for x in (18, 42, 66):
        p.box(x, 62, x + 14, 78, 1, 0)


def defences(p):
    p.area([(16, 94), (24, 66), (76, 66), (84, 94)])
    p.area([(24, 60), (28, 36), (44, 26), (64, 28), (74, 44), (76, 60)])
    p.line([(56, 42), (92, 14)], 12)
    p.line([(84, 8), (97, 22)], 8, round_ends=False)
    p.box(36, 76, 64, 82, 1, 0)


def harvest(p):
    p.line([(22, 92), (62, 40)], 12)
    p.area([(18, 26), (44, 10), (72, 20), (92, 44), (94, 72), (78, 50), (58, 34), (38, 26)])


def evacuate(p):
    p.box(6, 6, 54, 94, 4)
    p.box(16, 16, 54, 84, 2, 0)
    p.line([(32, 50), (68, 50)], 14, round_ends=False)
    p.head(98, 50, 0, 36)


def cancel(p):
    p.line([(16, 16), (84, 84)], 19)
    p.line([(84, 16), (16, 84)], 19)


def turn(p):
    p.arc(50, 52, 35, -40, 230, 12)
    p.head(86, 8, -62, 34)
    p.area([(84, 6), (92, 44), (56, 32)])


def confirm(p):
    p.line([(12, 54), (38, 80), (88, 22)], 19)


def back(p):
    p.head(4, 38, 180, 40)
    p.line([(40, 38), (66, 38)], 14, round_ends=False)
    p.arc(66, 60, 22, -90, 90, 14)
    p.line([(66, 82), (30, 82)], 14)


# The player's help.

def idle_worker(p):
    p.area([(8, 78), (8, 72), (92, 72), (92, 78), (84, 88), (16, 88)])
    p.arc(50, 70, 21, 180, 360, 38)
    p.area([(8, 70), (92, 70), (92, 76), (8, 76)], 0)
    p.box(43, 28, 57, 62, 2)
    p.line([(36, 38), (36, 66)], 4, 0, False)
    p.line([(64, 38), (64, 66)], 4, 0, False)
    p.text(80, 18, "Z", 36)
    p.text(60, 9, "z", 24)


def corners(p, width=9, length=22):
    for x, y in ((0, 0), (1, 0), (1, 1), (0, 1)):
        cx, cy = 6 + x * 88, 6 + y * 88
        dx, dy = (1 - 2 * x) * length, (1 - 2 * y) * length
        p.line([(cx + dx, cy), (cx, cy), (cx, cy + dy)], width)


def select_army(p):
    corners(p)
    tank(p, 18, 15, 0.64)


def frame(p):
    corners(p, 10, 26)
    p.box(36, 36, 64, 64, 3)


def group(p):
    person(p, 24, 24, 0.5)
    person(p, 0, 50, 0.5)
    person(p, 50, 50, 0.5)


# Powers.

def repair_swarm(p):
    q = Pen(p.font)
    repair(q)
    small = q.image.resize((int(q.image.width * 0.66),) * 2, Image.LANCZOS)
    p.image.paste(255, (int(q.image.width * 0.17),) * 2, small)
    p.draw = ImageDraw.Draw(p.image)
    for i, angle in enumerate((-160, -118, -76, 20, 62, 104)):
        a = math.radians(angle)
        r = 46
        p.disc(50 + r * math.cos(a), 50 + r * math.sin(a), 7 - (i % 3) * 1.2)


def emp(p):
    p.area(moved(BOLT, 0.62, 19, 19))
    for r, w in ((46, 8),):
        for start in (-62, 28, 118, 208):
            p.arc(50, 50, r, start, start + 64, w)


def orbital_strike(p):
    p.area([(42, 0), (58, 0), (62, 70), (38, 70)])
    p.oval(50, 76, 46, 18)
    p.oval(50, 76, 35, 11, 0)
    p.oval(50, 76, 24, 7)
    p.line([(22, 8), (22, 44)], 7)
    p.line([(78, 8), (78, 44)], 7)


def war_drums(p):
    p.area([(16, 40), (84, 40), (78, 84), (22, 84)])
    p.oval(50, 84, 28, 9)
    p.oval(50, 40, 36, 13)
    p.oval(50, 40, 27, 7.5, 0)
    p.line([(19, 60), (32, 82), (44, 56), (56, 82), (68, 56), (80, 74)], 5, 0)
    p.line([(8, 6), (44, 38)], 8)
    p.line([(92, 6), (56, 38)], 8)
    p.disc(44, 38, 7)
    p.disc(56, 38, 7)


def rocket(p):
    p.area([(50, 0), (64, 18), (68, 40), (64, 70), (36, 70), (32, 40), (36, 18)])
    p.area([(32, 46), (14, 66), (14, 84), (35, 70)])
    p.area([(68, 46), (86, 66), (86, 84), (65, 70)])
    p.area([(40, 76), (60, 76), (56, 90), (50, 100), (44, 90)])
    p.disc(50, 34, 8, 0)


def doom_rocket(p):
    p.turned(-32, rocket)


def shield_surge(p):
    p.arc(50, 72, 43, 180, 360, 10)
    p.arc(50, 72, 26, 180, 360, 7)
    p.line([(3, 80), (97, 80)], 10)
    p.disc(50, 70, 9)
    p.area([(50, 0), (62, 16), (38, 16)])


def rift_storm(p):
    points = []
    for arm in (0, 120, 240):
        points = []
        for i in range(30):
            t = i / 29
            a = math.radians(arm + t * 210)
            r = 9 + 38 * t
            points.append((50 + r * math.cos(a), 50 + r * math.sin(a)))
        for i, (a, b) in enumerate(zip(points, points[1:])):
            p.line([a, b], 14 - 10 * i / 29)
    p.disc(50, 50, 11)


def radar(p):
    p.ring(50, 50, 42, 9)
    p.ring(50, 50, 21, 5)
    p.area([(50, 50)] + [(50 + 42 * math.cos(math.radians(a)), 50 + 42 * math.sin(math.radians(a))) for a in range(-90, -24, 6)])
    p.disc(30, 62, 6)


def radar_sweep(p):
    radar(p)


def paradrop(p):
    p.area([(4, 42), (12, 20), (30, 6), (50, 2), (70, 6), (88, 20), (96, 42), (81, 36), (66, 42), (50, 36), (34, 42), (19, 36)])
    for x in (8, 34, 66, 92):
        p.line([(x, 42), (50 + (x - 50) * 0.18, 74)], 4)
    p.box(36, 72, 64, 97, 3)


# The match.

def menu(p):
    for y in (22, 50, 78):
        p.line([(14, y), (86, y)], 14)


def pause(p):
    p.box(20, 12, 42, 88, 4)
    p.box(58, 12, 80, 88, 4)


def play(p):
    p.area([(22, 8), (90, 50), (22, 92)])


def faster(p):
    p.area([(4, 14), (50, 50), (4, 86)])
    p.area([(50, 14), (96, 50), (50, 86)])


def objective(p):
    p.ring(50, 50, 41, 11)
    p.ring(50, 50, 21, 9)
    p.disc(50, 50, 7)


def alarm(p):
    p.area([(50, 4), (99, 92), (1, 92)])
    p.line([(50, 36), (50, 62)], 11, 0)
    p.disc(50, 78, 6.5, 0)


def good(p):
    p.disc(50, 50, 46)
    p.line([(27, 52), (44, 69), (74, 33)], 12, 0)


def radar_off(p):
    radar(p)
    p.line([(8, 92), (92, 8)], 22, 0)
    p.line([(8, 92), (92, 8)], 10)


# Menus.

def sword(p):
    p.area([(46, 60), (46, 10), (50, 0), (54, 10), (54, 60)])
    p.box(32, 60, 68, 69, 2)
    p.box(45.5, 69, 54.5, 90, 2)
    p.disc(50, 93, 7)


def skirmish(p):
    p.turned(42, sword)
    q = Pen(p.font)
    q.turned(-42, sword)
    p.cut(lambda r: r.turned(-42, lambda s: s.box(41, -4, 59, 62, 1)))
    p.image.paste(255, mask=q.image)
    p.draw = ImageDraw.Draw(p.image)


def campaign(p):
    p.area([(4, 20), (34, 8), (34, 80), (4, 92)])
    p.area([(38, 8), (62, 20), (62, 92), (38, 80)])
    p.area([(66, 20), (96, 8), (96, 80), (66, 92)])
    p.line([(14, 70), (26, 52), (46, 56), (58, 40), (78, 44)], 6, 0)
    p.line([(74, 32), (90, 52)], 6, 0)
    p.line([(90, 32), (74, 52)], 6, 0)


def online(p):
    p.ring(50, 50, 42, 9)
    p.oval(50, 50, 22, 42)
    p.oval(50, 50, 15, 36, 0)
    p.line([(8, 50), (92, 50)], 7, round_ends=False)
    p.line([(16, 27), (84, 27)], 6, round_ends=False)
    p.line([(16, 73), (84, 73)], 6, round_ends=False)
    p.line([(50, 8), (50, 92)], 7, round_ends=False)


def options(p):
    for i in range(8):
        a = i * 45
        p.turned(a, lambda q: q.area([(39, 14), (43, 1), (57, 1), (61, 14)]))
    p.disc(50, 50, 38)
    p.disc(50, 50, 16, 0)


def credits(p):
    p.ring(50, 50, 42, 9)
    p.disc(50, 28, 7)
    p.box(43, 42, 57, 76, 3)


def quit(p):
    p.arc(50, 54, 38, -52, 232, 12, round_ends=True)
    p.line([(50, 6), (50, 48)], 13)


def save(p):
    p.area([(8, 8), (76, 8), (92, 24), (92, 92), (8, 92)])
    p.box(28, 8, 68, 34, 1, 0)
    p.box(52, 12, 62, 30, 1)
    p.box(22, 52, 78, 92, 2, 0)
    p.box(32, 62, 68, 68, 1)
    p.box(32, 76, 68, 82, 1)


def load(p):
    p.area([(4, 14), (36, 14), (46, 26), (92, 26), (92, 40), (22, 40), (10, 78), (4, 78)])
    p.area([(26, 46), (99, 46), (84, 90), (12, 90)])


def restart(p):
    p.arc(50, 52, 36, -20, 250, 13)
    p.area([(99, 48), (66, 40), (90, 12)])


def person(p, x=0, y=0, s=1.0):
    cx, cy = moved([(50, 28)], s, x, y)[0]
    p.disc(cx, cy, 22 * s)
    body = [(8, 96), (10, 74), (24, 60), (40, 55), (60, 55), (76, 60), (90, 74), (92, 96)]
    p.area(moved(body, s, x, y))


def computer(p):
    p.box(14, 26, 86, 84, 8)
    p.line([(50, 24), (50, 10)], 7)
    p.disc(50, 9, 8)
    p.disc(34, 48, 8.5, 0)
    p.disc(66, 48, 8.5, 0)
    p.box(32, 66, 68, 74, 2, 0)
    p.box(2, 42, 10, 66, 2)
    p.box(90, 42, 98, 66, 2)


def plus(p):
    p.line([(50, 14), (50, 86)], 18)
    p.line([(14, 50), (86, 50)], 18)


def minus(p):
    p.line([(14, 50), (86, 50)], 18)


def lock(p):
    p.arc(50, 36, 23, 180, 360, 12)
    p.box(21, 34, 33, 54, 0)
    p.box(67, 34, 79, 54, 0)
    p.box(12, 46, 88, 94, 6)
    p.disc(50, 65, 8, 0)
    p.box(46, 66, 54, 82, 2, 0)


def copy(p):
    p.frame(6, 6, 66, 70, 10)
    p.box(28, 26, 98, 98, 4, 0)
    p.box(34, 32, 94, 94, 4)


def refresh(p):
    p.arc(50, 50, 36, 195, 335, 12)
    p.arc(50, 50, 36, 15, 155, 12)
    p.area([(99, 20), (92, 54), (62, 38)])
    p.area([(1, 80), (8, 46), (38, 62)])


def host(p):
    p.area([(4, 24), (28, 48), (50, 10), (72, 48), (96, 24), (86, 76), (14, 76)])
    p.box(14, 82, 86, 94, 2)
    p.disc(4, 22, 7)
    p.disc(50, 9, 8)
    p.disc(96, 22, 7)


def check(p):
    confirm(p)


def sound(p):
    p.area([(4, 36), (22, 36), (48, 12), (48, 88), (22, 64), (4, 64)])
    p.arc(50, 50, 20, -48, 48, 9, round_ends=True)
    p.arc(50, 50, 40, -52, 52, 9, round_ends=True)


def music(p):
    p.line([(36, 78), (36, 18), (86, 8), (86, 66)], 9)
    p.area([(32, 14), (90, 3), (90, 22), (32, 34)])
    p.oval(24, 80, 18, 14)
    p.oval(74, 69, 18, 14)


def voice(p):
    p.box(4, 8, 96, 72, 12)
    p.area([(24, 68), (50, 68), (22, 96)])
    for x, h in ((26, 9), (42, 19), (58, 13), (74, 7)):
        p.line([(x, 40 - h), (x, 40 + h)], 8, 0)


def language(p):
    p.box(2, 8, 62, 66, 6)
    p.area([(12, 62), (30, 62), (12, 82)])
    p.text(32, 37, "A", 52, 0)
    p.box(44, 36, 100, 92, 8, 0)
    p.frame(48, 40, 98, 88, 7, 6)
    p.area([(88, 84), (72, 84), (88, 100)])
    p.line([(60, 55), (86, 55)], 6)
    p.line([(73, 48), (73, 56)], 6)
    p.line([(82, 57), (62, 77)], 6)
    p.line([(65, 60), (84, 77)], 6)


def display(p):
    p.frame(4, 10, 96, 74, 10)
    p.area([(40, 74), (60, 74), (66, 90), (34, 90)])
    p.box(24, 86, 76, 94, 2)


def camera(p):
    p.area([(30, 24), (38, 10), (62, 10), (70, 24)])
    p.box(4, 22, 96, 86, 8)
    p.disc(50, 54, 23, 0)
    p.disc(50, 54, 14)
    p.disc(84, 34, 5, 0)


def size(p):
    p.line([(28, 72), (72, 28)], 12)
    p.head(94, 6, -45, 38)
    p.head(6, 94, 135, 38)


def shake(p):
    p.turned(12, lambda q: q.frame(30, 14, 70, 86, 9, 7))
    p.arc(50, 50, 44, 148, 212, 8, round_ends=True)
    p.arc(50, 50, 44, -32, 32, 8, round_ends=True)


def left(p):
    p.line([(66, 12), (30, 50), (66, 88)], 17)


def right(p):
    p.line([(34, 12), (70, 50), (34, 88)], 17)


def star_(p):
    p.area(star(50, 54, 52, 22, 5))


def mirrored(points):
    return [(100 - x, y) for x, y in points]


def emblem_alliance(p):
    """A winged blade."""
    p.area([(50, 0), (63, 44), (50, 100), (37, 44)])
    p.line([(50, 8), (50, 90)], 3, 0, False)
    for wing in (
        [(33, 24), (0, 8), (9, 34), (33, 52)],
        [(33, 58), (12, 42), (20, 62), (37, 76)],
    ):
        p.area(wing)
        p.area(mirrored(wing))


def emblem_demon(p):
    """A horned helmet with a grate for a mouth."""
    horn = [(30, 44), (13, 58), (2, 34), (6, 2), (15, 24), (38, 30)]
    p.area(horn)
    p.area(mirrored(horn))
    p.area([(36, 28), (64, 28), (80, 46), (78, 68), (66, 98), (34, 98), (22, 68), (20, 46)])
    eye = [(27, 48), (45, 58), (43, 66), (29, 60)]
    p.area(eye, 0)
    p.area(mirrored(eye), 0)
    for x in (39, 50, 61):
        p.line([(x, 76), (x, 100)], 5, 0, False)


def emblem_chaos(p):
    """A crystal held by three claws."""
    for start in (-150, -30, 90):
        outside, inside = [], []
        for i in range(25):
            u = i / 24
            angle = math.radians(start + 118 * u)
            far = 50 - 17 * u * u
            thick = 21 * (1 - u) ** 0.65 * min(1, 0.35 + u * 5)
            outside.append((50 + far * math.cos(angle), 50 + far * math.sin(angle)))
            inside.append((50 + (far - thick) * math.cos(angle), 50 + (far - thick) * math.sin(angle)))
        p.area(outside + inside[::-1])
    p.area([(50, 27), (62, 50), (50, 73), (38, 50)])
    p.line([(50, 27), (50, 73)], 3, 0, False)


def names(repo):
    text = (Path(repo) / "src/ui/glyphs.rs").read_text()
    body = re.search(r"enum Glyph \{(.*?)\n\}", text, re.S).group(1)
    return re.findall(r"^    ([A-Z]\w*),", body, re.M)


def main():
    repo, out = sys.argv[1:3]
    font = str(Path(repo) / "assets/fonts/BarlowCondensed-SemiBold.ttf")
    wanted = names(repo)
    rows = -(-len(wanted) // IN_A_ROW)
    alpha = Image.new("L", (IN_A_ROW * CELL, rows * CELL), 0)
    for i, name in enumerate(wanted):
        snake = re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower()
        paint = globals().get(snake + "_") or globals()[snake]
        pen = Pen(font)
        paint(pen)
        small = pen.image.resize((CELL, CELL), Image.LANCZOS)
        alpha.paste(small, (i % IN_A_ROW * CELL, i // IN_A_ROW * CELL))
    sheet = Image.merge("LA", (Image.new("L", alpha.size, 255), alpha))
    sheet.save(out, optimize=True)
    print(len(wanted), "signs,", sheet.size)


if __name__ == "__main__":
    main()

"""Draws the pointers: python tools/art/cursors.py <out.png>

One for each name of `Shape` in src/ui/cursor.rs, in that order, side by side, 40 pixels wide. The
arrows point with (5, 4), the others with their middle."""

import math
import sys

from PIL import Image, ImageDraw, ImageFilter

SIDE = 40
FINE = 8
STEEL = (8, 12, 16)
WHITE = (236, 238, 232)
GOLD = (255, 194, 76)
GREEN = (96, 255, 132)
RED = (255, 70, 48)
GREY = (176, 182, 186)


class Sheet:
    """Shapes in one colour; the dark rim comes at the end."""

    def __init__(self):
        self.mask = Image.new("L", (SIDE * FINE, SIDE * FINE), 0)
        self.draw = ImageDraw.Draw(self.mask)

    def area(self, points, ink=255):
        self.draw.polygon([(x * FINE, y * FINE) for x, y in points], fill=ink)

    def arc(self, radius, start, end, width):
        c, r = SIDE / 2 * FINE, (radius + width / 2) * FINE
        self.draw.arc((c - r, c - r, c + r, c + r), start, end, fill=255, width=int(width * FINE))

    def bar(self, angle, near, far, width):
        """A line that leads away from the middle."""
        c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
        w = width / 2
        points = [(near, -w), (far, -w), (far, w), (near, w)]
        self.area([(SIDE / 2 + a * c - b * s, SIDE / 2 + a * s + b * c) for a, b in points])

    def finish(self, colour):
        rim = self.mask.filter(ImageFilter.MaxFilter(2 * int(1.4 * FINE) + 1))
        rim = rim.filter(ImageFilter.GaussianBlur(0.25 * FINE))
        picture = Image.new("RGBA", self.mask.size, STEEL + (0,))
        picture.paste(Image.new("RGBA", self.mask.size, STEEL + (255,)), mask=rim)
        picture.paste(Image.new("RGBA", self.mask.size, colour + (255,)), mask=self.mask)
        return picture.resize((SIDE, SIDE), Image.LANCZOS)


def arrow(colour):
    sheet = Sheet()
    sheet.area([(5, 4), (5, 28.5), (11.4, 23.2), (16.2, 33.2), (20.6, 31.1), (15.9, 21.4), (24.2, 20.6)])
    return sheet.finish(colour)


def closed():
    sheet = Sheet()
    sheet.arc(11, 0, 360, 3.0)
    sheet.bar(45, -10, 10, 3.0)
    return sheet.finish(GREY)


def move():
    """Four angles that point at the place."""
    sheet = Sheet()
    for angle in (0, 90, 180, 270):
        c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
        points = [(4.5, 0), (10.5, -6), (14.5, -6), (8.5, 0), (14.5, 6), (10.5, 6)]
        sheet.area([(SIDE / 2 + a * c - b * s, SIDE / 2 + a * s + b * c) for a, b in points])
    return sheet.finish(GREEN)


def work():
    """The corners of a frame around the thing."""
    sheet = Sheet()
    for angle in (45, 135, 225, 315):
        c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
        points = [(17.5, 0), (9.6, -7.9), (7.5, -5.8), (13.3, 0), (7.5, 5.8), (9.6, 7.9)]
        sheet.area([(SIDE / 2 + a * c - b * s, SIDE / 2 + a * s + b * c) for a, b in points])
    sheet.area([(20, 16), (24, 20), (20, 24), (16, 20)])
    return sheet.finish(GOLD)


def attack():
    sheet = Sheet()
    for start in (22, 112, 202, 292):
        sheet.arc(10.5, start, start + 46, 2.8)
    for angle in (0, 90, 180, 270):
        sheet.bar(angle, 6.0, 16.5, 2.6)
    sheet.area([(20, 18), (22, 20), (20, 22), (18, 20)])
    return sheet.finish(RED)


def main():
    pointers = [arrow(WHITE), arrow(GOLD), closed(), move(), work(), attack()]
    sheet = Image.new("RGBA", (SIDE * len(pointers), SIDE))
    for i, pointer in enumerate(pointers):
        sheet.paste(pointer, (i * SIDE, 0))
    sheet.save(sys.argv[1], optimize=True)


if __name__ == "__main__":
    main()

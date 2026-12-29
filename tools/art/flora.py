"""Trees, shrubs and grass: draws the leaf atlas and builds the meshes.   flora.py <out dir>   -> flora.png, flora.glb

Everything is drawn and built here, nothing is external. Vertex colour: rgb shade, alpha how much the wind moves the point.
"""
import os, sys
import cv2, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb

rng = np.random.default_rng(7)
CELL, GRID, OVER = 256, 4, 4          # atlas cells, cells per side, supersampling
BIG = CELL * OVER
NAMES = ['fir', 'fir_snow', 'leaf', 'leaf_light', 'shrub_dry', 'acacia', 'grass', 'grass_dry',
         'twigs', 'fern', 'bark', 'bark_dark', 'flowers', 'reed', 'grass_snow', 'leaf_red']


def rgb(text):
    return np.array([int(text[i:i + 2], 16) for i in (4, 2, 0)], float)     # BGR


class Card:
    def __init__(self):
        self.colour = np.zeros((BIG, BIG, 3), np.uint8)
        self.alpha = np.zeros((BIG, BIG), np.uint8)

    def poly(self, points, colour):
        p = [np.round(np.asarray(points) * BIG * 8).astype(np.int32)]
        cv2.fillPoly(self.colour, p, np.clip(colour, 0, 255).tolist(), cv2.LINE_AA, 3)
        cv2.fillPoly(self.alpha, p, 255, cv2.LINE_AA, 3)

    def line(self, a, b, width, colour):
        p = [tuple(np.round(np.asarray(q) * BIG * 8).astype(int).tolist()) for q in (a, b)]
        w = max(1, int(width * BIG))
        cv2.line(self.colour, *p, np.clip(colour, 0, 255).tolist(), w, cv2.LINE_AA, 3)
        cv2.line(self.alpha, *p, 255, w, cv2.LINE_AA, 3)

    def leaf(self, at, angle, length, width, colour, fold=.25):
        d = np.array([np.cos(angle), np.sin(angle)]); n = np.array([-d[1], d[0]])
        t = np.linspace(0, 1, 7); w = np.sin(np.pi * t ** .8) * width / 2
        spine = np.asarray(at) + np.outer(t * length, d)
        self.poly(np.vstack([spine + np.outer(w, n), spine[::-1]]), colour * (1 - fold))
        self.poly(np.vstack([spine - np.outer(w, n), spine[::-1]]), colour * (1 + fold))

    def done(self):
        colour = cv2.resize(self.colour, (CELL, CELL), interpolation=cv2.INTER_AREA).astype(np.float32)
        alpha = cv2.resize(self.alpha, (CELL, CELL), interpolation=cv2.INTER_AREA).astype(np.float32) / 255
        # colour under the edge comes from the plant, not from the empty background
        weight = cv2.resize((self.alpha > 128).astype(np.float32), (CELL, CELL), interpolation=cv2.INTER_AREA)
        total, share = colour.copy(), alpha.copy()
        fill = np.where(alpha[..., None] > .02, colour / np.maximum(alpha, .02)[..., None], 0)
        have = (alpha > .5).astype(np.float32)
        base = fill * have[..., None]
        for sigma in (1.5, 4, 12, 40, 120):
            blur, w = cv2.GaussianBlur(base, (0, 0), sigma), cv2.GaussianBlur(have, (0, 0), sigma)
            hole = have < .5
            base[hole] = (blur / np.maximum(w, 1e-6)[..., None])[hole]
            have = np.maximum(have, (w > .02).astype(np.float32))
        return np.dstack([np.clip(base, 0, 255), alpha * 255]).astype(np.uint8)


def conifer(snow):
    c = Card(); dark, light = rgb('1f3a24'), rgb('4d6b3a')
    def needles(a, b, size):
        a, b = np.asarray(a), np.asarray(b); d = (b - a) / np.linalg.norm(b - a); angle = np.arctan2(d[1], d[0])
        for t in np.linspace(0, 1, int(np.linalg.norm(b - a) * 230)):
            for side in (-1, 1):
                at = a + (b - a) * t
                k = rng.uniform(.6, 1.1) * size * (1 - .45 * t)
                tint = dark + (light - dark) * rng.random() ** 1.4 * (.5 + .5 * t)
                aim = angle + side * rng.uniform(.55, 1.05)
                c.line(at, at + k * np.array([np.cos(aim), np.sin(aim)]), .0052, tint)
    stem = [(.5, .02), (.5, .97)]
    for t in np.linspace(.06, .93, 17):
        for side in (-1, 1):
            root = np.array([.5, .02 + .95 * t]); reach = .43 * (1 - t) ** .75 + .03
            tip = root + reach * np.array([side * .86, .52]) * rng.uniform(.85, 1.08)
            c.line(root, tip, .006, rgb('4a3626')); needles(root, tip, .062)
    c.line(*stem, .012, rgb('4a3626')); needles(*stem, .06)
    if snow:
        for _ in range(130):
            p = np.array([.5 + rng.normal() * .2, rng.uniform(.06, .95)])
            if c.alpha[int(p[1] * BIG) % BIG, int(np.clip(p[0], 0, .999) * BIG)]:
                r = rng.uniform(.012, .032); a = np.linspace(0, 2 * np.pi, 11)[:-1]
                blob = p + np.c_[np.cos(a), np.sin(a) * .8] * r * rng.uniform(.7, 1.15, (10, 1))
                c.poly(blob, rgb('dfe8f2') * rng.uniform(.86, 1.02))
    return c.done()


def foliage(dark, light, size, count, wide=.55, spread=.44, stems='5a4632'):
    c = Card(); dark, light = rgb(dark), rgb(light)
    for _ in range(9):
        a = rng.uniform(0, 2 * np.pi); c.line((.5, .5), .5 + spread * .85 * np.array([np.cos(a), np.sin(a)]), .008, rgb(stems))
    for i in range(count):
        depth = i / count                                   # later leaves lie on top and catch more light
        r = spread * np.sqrt(rng.random()) * rng.uniform(.75, 1.02); a = rng.uniform(0, 2 * np.pi)
        at = .5 + r * np.array([np.cos(a), np.sin(a)])
        tint = dark + (light - dark) * np.clip(depth * .8 + rng.normal() * .16, 0, 1)
        k = size * rng.uniform(.7, 1.2)
        aim = a + rng.normal() * .8
        c.leaf(at - k * .5 * np.array([np.cos(aim), np.sin(aim)]), aim, k, k * wide, tint, .12)
    return c.done()


def blades(dark, light, count, height, lean, width):
    c = Card(); dark, light = rgb(dark), rgb(light)
    for i in range(count):
        x = .5 + rng.normal() * .13; h = height * rng.uniform(.5, 1); bend = (x - .5) * lean * 2 + rng.normal() * lean * .5
        t = np.linspace(0, 1, 9); path = np.c_[x + bend * t ** 1.8, .985 - h * t * (1 - .12 * t * abs(bend) * 3)]
        w = width * (1 - t) ** .7 * rng.uniform(.7, 1.2) / 2 + .0006
        tint = dark + (light - dark) * np.clip(i / count * .8 + rng.random() * .3, 0, 1)
        c.poly(np.vstack([path - np.c_[w, 0 * w], (path + np.c_[w, 0 * w])[::-1]]), tint * .92)
        c.poly(np.vstack([path - np.c_[w, 0 * w], path[::-1]]), tint * 1.08)
    return c.done()


def meadow():
    """Flower heads and leaves, seen from above."""
    own = np.random.default_rng(3); c = Card()
    def spot(): r, a = .44 * np.sqrt(own.random()), own.uniform(0, 2 * np.pi); return .5 + r * np.array([np.cos(a), np.sin(a)])
    for _ in range(90):
        c.leaf(spot(), own.uniform(0, 2 * np.pi), own.uniform(.05, .1), .016, rgb('47662b') * own.uniform(.8, 1.3), .1)
    for tint, count in (('ece6d8', 26), ('e3b63c', 20), ('9b78c4', 12)):
        for _ in range(count):
            at, r = spot(), own.uniform(.016, .026)
            for k in range(6):
                c.leaf(at, k * np.pi / 3 + own.random() * .3, r, r * .75, rgb(tint) * own.uniform(.85, 1.08), .05)
            c.poly(at + .3 * r * np.c_[np.cos(np.arange(6)), np.sin(np.arange(6))], rgb('b98a2e'))
    return c.done()


def twigs(colour):
    c = Card()
    def grow(at, angle, length, width, level):
        tip = at + length * np.array([np.cos(angle), np.sin(angle)])
        c.line(at, tip, width, rgb(colour) * rng.uniform(.8, 1.2))
        if level:
            for t in np.linspace(.3, 1, 5):
                grow(at + (tip - at) * t, angle + rng.choice([-1, 1]) * rng.uniform(.35, .8), length * rng.uniform(.4, .62), width * .6, level - 1)
    grow(np.array([.5, .02]), np.pi / 2, .55, .017, 3)
    return c.done()


def fern():
    c = Card()
    for a in np.linspace(-1.15, 1.15, 9):
        root = np.array([.5, .97]); L = .8 * (1 - .22 * abs(a)); d = np.array([np.sin(a), -np.cos(a)])
        tint = rgb('35562c') + (rgb('7d9a4a') - rgb('35562c')) * rng.uniform(.2, .9)
        for t in np.linspace(.12, 1, 22):
            p = root + d * L * t + np.array([0, .16 * t * t * abs(a)])
            for s in (-1, 1):
                k = .10 * np.sin(np.pi * (t * .9 + .1)) + .012
                c.leaf(p, np.arctan2(d[1], d[0]) + s * 1.15, k, k * .34, tint * rng.uniform(.85, 1.15), .12)
    return c.done()


def bark(colour):
    noise = rng.random((CELL, CELL)).astype(np.float32)
    ridges = cv2.GaussianBlur(np.tile(noise, (3, 3)), (0, 0), sigmaX=1.6, sigmaY=14)[CELL:2 * CELL, CELL:2 * CELL]
    ridges = (ridges - ridges.min()) / np.ptp(ridges)
    fine = cv2.GaussianBlur(np.tile(rng.random((CELL, CELL)).astype(np.float32), (3, 3)), (0, 0), 1.2)[CELL:2 * CELL, CELL:2 * CELL]
    shade = .45 + .9 * ridges + (fine - .5) * .8
    return np.dstack([np.clip(rgb(colour) * shade[..., None], 0, 255), np.full((CELL, CELL), 255.)]).astype(np.uint8)


def atlas():
    cards = {
        'fir': conifer(False), 'fir_snow': conifer(True),
        'leaf': foliage('24401c', '7f9a45', .075, 620), 'leaf_light': foliage('3d5a22', 'a9b45a', .07, 560),
        'leaf_red': foliage('5a2a16', 'c07a3a', .07, 560), 'acacia': foliage('4a522a', '9a9c5c', .038, 1500, .42),
        'shrub_dry': foliage('6a5834', 'b7a06a', .045, 520, .3), 'twigs': twigs('4b4038'), 'fern': fern(),
        'grass': blades('3a5526', '93a855', 95, .92, .30, .026), 'grass_dry': blades('7a6236', 'd2b677', 85, .85, .34, .020),
        'grass_snow': blades('6f6a4c', 'd8dccf', 60, .7, .34, .022), 'flowers': meadow(),
        'reed': blades('4c5a2c', 'a3a45e', 60, .97, .16, .024), 'bark': bark('8a7560'), 'bark_dark': bark('4a3c33'),
    }
    sheet = np.zeros((CELL * GRID, CELL * GRID, 4), np.uint8)
    for i, name in enumerate(NAMES):
        y, x = divmod(i, GRID)
        sheet[y * CELL:(y + 1) * CELL, x * CELL:(x + 1) * CELL] = cards[name]
    return sheet


def cell(name):
    y, x = divmod(NAMES.index(name), GRID); pad = 1.5 / CELL
    return np.array([x + pad, y + pad]) / GRID, (1 - 2 * pad) / GRID


class Plant:
    def __init__(self):
        self.p, self.n, self.t, self.c, self.f = [], [], [], [], []

    def add(self, points, normals, uvs, shades, faces):
        base = sum(map(len, self.p))
        self.p.append(np.asarray(points, float)); self.n.append(np.asarray(normals, float)); self.t.append(np.asarray(uvs, float))
        self.c.append(np.asarray(shades, float)); self.f.append(np.asarray(faces) + base)

    def limb(self, a, b, ra, rb, skin='bark', sides=6, sway=(0, 0)):
        a, b = np.asarray(a, float), np.asarray(b, float); d = (b - a) / np.linalg.norm(b - a)
        u = np.cross(d, [0, 0, 1] if abs(d[2]) < .9 else [1, 0, 0]); u /= np.linalg.norm(u); v = np.cross(d, u)
        at, size = cell(skin); turn = np.linspace(0, 2 * np.pi, sides + 1)
        ring = np.outer(np.cos(turn), u) + np.outer(np.sin(turn), v)
        uv = np.linspace(0, 1, sides + 1)
        self.add(np.vstack([a + ring * ra, b + ring * rb]), np.vstack([ring, ring]),
                 np.vstack([at + size * np.c_[uv, 0 * uv + .98], at + size * np.c_[uv, 0 * uv + .02]]),
                 np.vstack([np.tile([.75, .75, .75, sway[0]], (sides + 1, 1)), np.tile([1, 1, 1, sway[1]], (sides + 1, 1))]),
                 [f for i in range(sides) for f in ([i, i + sides + 1, i + 1], [i + 1, i + sides + 1, i + sides + 2])])

    def strip(self, name, path, across, width, normal, shade, sway, flip=False):
        """A card along `path` (root to tip); the picture's root is at its top (v 0) unless flipped."""
        path = np.asarray(path, float); k = len(path); at, size = cell(name); v = np.linspace(0, 1, k)
        if flip: v = 1 - v
        half = np.asarray(across, float) * width / 2
        points = np.vstack([path - half, path + half])
        uvs = np.vstack([at + size * np.c_[0 * v, v], at + size * np.c_[0 * v + 1, v]])
        normals = np.tile(normal, (2 * k, 1)) if np.ndim(normal) == 1 else np.vstack([normal, normal])
        shades = np.vstack([np.c_[np.tile(np.asarray(shade).reshape(-1, 1), (1 if np.ndim(shade) else k, 3)), np.broadcast_to(sway, k)]] * 2)
        self.add(points, normals, uvs, shades, [f for i in range(k - 1) for f in ([i, i + k, i + 1], [i + 1, i + k, i + k + 1])])

    def mesh(self):
        n = np.vstack(self.n); n /= np.linalg.norm(n, axis=1, keepdims=True)
        # glTF: y up
        turn = lambda a: a[:, [0, 2, 1]] * [1, 1, -1]
        return np.vstack(self.f), {'POSITION': turn(np.vstack(self.p)), 'NORMAL': turn(n), 'TEXCOORD_0': np.vstack(self.t), 'COLOR_0': np.vstack(self.c)}


def fir(height, reach, card):
    plant = Plant(); plant.limb((0, 0, -.2), (0, 0, height * .96), .13 * height / 4, .02, 'bark_dark', 6, (0, .5))
    levels = int(height * 3.6)
    for i in range(levels):
        t = i / (levels - 1); z = height * (.12 + .84 * t); length = reach * (1 - t) ** .85 + .16; count = int(round(8 - 4 * t))
        for k in range(count):
            a = (k + .5 * (i % 2) + rng.uniform(-.2, .2)) * 2 * np.pi / count + i * .4
            out = np.array([np.cos(a), np.sin(a), 0]); L = length * rng.uniform(.85, 1.12); drop = .10 + .30 * (1 - t)
            path = [np.array([0, 0, z]), out * L * .55 + [0, 0, z + L * (.10 - drop * .3)], out * L + [0, 0, z - L * drop]]
            normal = np.array([out * .15 + [0, 0, 1], out * .55 + [0, 0, .9], out + [0, 0, .55]])
            plant.strip(card, path, np.cross([0, 0, 1], out), L * .95, normal, [.42, .8, 1.0], [.1 + .4 * t, .3 + .5 * t, .6 + .4 * t])
    top = np.array([0, 0, height])
    for a in (0, 1.57):
        plant.strip(card, [top - [0, 0, .5], top + [0, 0, .12]], [np.cos(a), np.sin(a), 0], .34, [.2, .2, 1], [.9, 1.], [.9, 1.])
    return plant.mesh()


def crown(plant, name, centre, radii, count, size, sway=.8, flat=0.):
    centre, radii = np.asarray(centre, float), np.asarray(radii, float)
    for i in range(count):
        d = rng.normal(size=3); d /= np.linalg.norm(d)
        if d[2] < -.45: d[2] *= -.5; d /= np.linalg.norm(d)
        at = centre + d * radii * rng.uniform(.72, 1.0)
        face = d * (1 - flat) + np.array([0, 0, 1]) * (.35 + flat) + rng.normal(size=3) * .28; face /= np.linalg.norm(face)
        u = np.cross(face, rng.normal(size=3)); u /= np.linalg.norm(u); v = np.cross(face, u)
        s = size * rng.uniform(.8, 1.2); shade = np.clip(.62 + .42 * d[2] + rng.normal() * .06, .35, 1.08)
        plant.strip(name, [at - v * s / 2, at + v * s / 2], u, s, d * .85 + [0, 0, .5], [shade, shade], [sway, sway])


def broadleaf(height, spread, name, blobs, size):
    plant = Plant(); fork = height * .38
    plant.limb((0, 0, -.2), (0, 0, fork), .15 * height / 4, .10 * height / 4, 'bark', 7, (0, .2))
    for i in range(blobs):
        a = i * 2 * np.pi / max(blobs - 1, 1) + rng.uniform(-.3, .3); middle = i == blobs - 1
        r = 0 if middle else spread * .55
        at = np.array([np.cos(a) * r, np.sin(a) * r, height * (.80 if middle else rng.uniform(.56, .68))])
        plant.limb((0, 0, fork * .92), at - [0, 0, .1], .07 * height / 4, .025, 'bark', 5, (.2, .7))
        k = spread * (.62 if middle else rng.uniform(.48, .6))
        crown(plant, name, at, (k, k, k * .78), 22 if middle else 17, size)
    return plant.mesh()


def acacia(height, spread):
    plant = Plant(); lean = rng.uniform(-.25, .25, 2); fork = np.array([lean[0], lean[1], height * .45])
    plant.limb((0, 0, -.2), fork, .12 * height / 3.4, .08 * height / 3.4, 'bark', 6, (0, .2))
    for i in range(5):
        a = i * 1.257 + rng.uniform(-.3, .3); at = fork + [np.cos(a) * spread * .55, np.sin(a) * spread * .55, height * rng.uniform(.38, .52)]
        plant.limb(fork, at, .05, .018, 'bark', 5, (.2, .6)); crown(plant, 'acacia', at, (spread * .5, spread * .5, .20), 13, .95, .7, .8)
    crown(plant, 'acacia', fork + [0, 0, height * .56], (spread * .45, spread * .45, .18), 10, .95, .7, .8)
    return plant.mesh()


def dead(height, skin, card):
    plant = Plant()
    def grow(at, d, length, radius, level):
        tip = at + d * length; plant.limb(at, tip, radius, radius * .55, skin, 6 if level > 1 else 4, (.25 * (3 - level) / 3, .25 * (4 - level) / 3))
        if level:
            for t in np.linspace(.45, 1, 3):
                side = rng.normal(size=3) * [1, 1, .4]; side /= np.linalg.norm(side); e = d * .55 + side * .75 + [0, 0, .18]; e /= np.linalg.norm(e)
                grow(at + (tip - at) * t, e, length * rng.uniform(.42, .62), radius * .5, level - 1)
        elif card:
            u = np.cross(d, rng.normal(size=3)); u /= np.linalg.norm(u)
            plant.strip(card, [tip - d * .1, tip + d * .7], u, .6, [0, 0, 1], [.8, 1.], [.6, .9])
    lean = np.array([rng.normal() * .12, rng.normal() * .12, 1]); lean /= np.linalg.norm(lean)
    grow(np.array([0, 0, -.2]), lean, height * .55, .12 * height / 3.4, 2)
    return plant.mesh()


def bush(name, radius, height, count, size):
    plant = Plant(); crown(plant, name, (0, 0, height * .35), (radius, radius, height * .6), count, size, .6)
    return plant.mesh()


def tuft(name, size, count=4, lean=.18):
    plant = Plant()
    for i in range(count):
        a = i * np.pi / count + rng.uniform(-.15, .15); u = np.array([np.cos(a), np.sin(a), 0]); out = np.array([-u[1], u[0], 0]) * rng.choice([-1, 1])
        plant.strip(name, [out * .03, out * lean * size + [0, 0, size * .92]], u, size, [0, 0, 1], [.55, 1.], [0, .9], flip=True)
    return plant.mesh()


def carpet(name, size, high):
    """A card that lies on the grass, a little hollow."""
    plant = Plant(); s = size / 2
    plant.strip(name, [(0, -s, high * 1.4), (0, 0, high), (0, s, high * 1.4)], (1, 0, 0), size, [0, 0, 1], [1., 1., 1.], [.4, .3, .4])
    return plant.mesh()


if __name__ == '__main__':
    out = sys.argv[1]; os.makedirs(out, exist_ok=True)
    cv2.imwrite(f'{out}/flora.png', atlas())
    plants = {
        'fir_a': fir(4.6, 1.35, 'fir'), 'fir_b': fir(3.7, 1.15, 'fir'), 'fir_c': fir(2.6, .9, 'fir'),
        'firsnow_a': fir(4.6, 1.35, 'fir_snow'), 'firsnow_b': fir(3.7, 1.15, 'fir_snow'), 'firsnow_c': fir(2.6, .9, 'fir_snow'),
        'oak_a': broadleaf(3.9, 1.7, 'leaf', 6, .98), 'oak_b': broadleaf(3.2, 1.4, 'leaf_light', 5, .92), 'oak_c': broadleaf(3.5, 1.5, 'leaf_red', 5, .92),
        'acacia_a': acacia(3.2, 1.7), 'acacia_b': acacia(2.7, 1.4),
        'dead_a': dead(3.6, 'bark_dark', 'twigs'), 'dead_b': dead(3.0, 'bark_dark', None), 'dead_c': dead(2.6, 'bark', 'twigs'),
        'shrub_a': bush('leaf', .55, .8, 16, .6), 'shrub_dry': bush('shrub_dry', .5, .7, 15, .6), 'shrub_b': bush('acacia', .5, .7, 15, .6),
        'grass': tuft('grass', .55), 'grass_dry': tuft('grass_dry', .5), 'grass_snow': tuft('grass_snow', .42), 'flowers': carpet('flowers', 1.3, .09),
        'reed': tuft('reed', .95, 4, .1), 'fern': tuft('fern', .7, 4, .45), 'twigs': tuft('twigs', .6, 3, .3),
    }
    glb.write(f'{out}/flora.glb', plants)
    for name, (faces, _) in plants.items():
        print(f'{name} {len(faces)}', end='  ')
    print()

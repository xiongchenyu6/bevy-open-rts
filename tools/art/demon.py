"""Demon: black riveted iron, bare steel and rust, brass pipes, furnace light. Metres, x right, y forward, z up."""
from kit import *
from mathutils.bvhtree import BVHTree

PALETTE = {
    'iron': dict(colour='#48423f', panel=(.56, .37), rivets=.052, rough=.50, metal=.12, wear=.95, worn='#bdb2a2', dirt='#5b402d', dust=.30),
    'steel': dict(colour='#aea596', panel=(.62, .43), rivets=.052, rough=.42, metal=.12, wear=.62, worn='#40372f', dirt='#6a4a33', dust=.26),
    'rust': dict(colour='#84563c', panel=(.58, .40), rivets=.052, rough=.62, wear=.75, worn='#c2b3a0', dirt='#3f2d22', dust=.26),
    'cast': dict(colour='#544c47', rough=.55, metal=.12, wear=.95, worn='#bdb2a2', dirt='#5b402d', grain=.8),  # iron without joints: domes, chimneys, round things
    'team': dict(colour='#d8d8d8', team=1., rough=.42, wear=.62, worn='#5a514a', dirt='#6a4a33', dust=.14),
    'flag': dict(colour='#d8d8d8', team=1., rough=.45, wear=.3, worn='#5a514a', dust=0., dirty=0.),  # team colour where the kit would paint dirt: inside horns, under guns
    'dark': dict(colour='#2b2726', rough=.60, wear=.50, worn='#8d8378', metal=.25),
    'bare': dict(colour='#b3aa9b', rough=.38, metal=.25, wear=.55, worn='#4a4038', dirt='#6a4a33', dust=.2),  # bare steel without joints: teeth, spikes, rims
    'metal': dict(colour='#8d8579', rough=.36, wear=.5, worn='#dcd4c5', metal=.45),
    'gun': dict(colour='#4a4440', rough=.36, wear=.8, worn='#bdb2a2', metal=.35),
    'brass': dict(colour='#cf963c', rough=.34, wear=.45, worn='#f4d79a', dirt='#4e3a22', metal=.45),
    'rubber': dict(colour='#262321', rough=.85, wear=.0, dirt='#6a4a33'),
    'track': dict(colour='#332f2c', rough=.62, wear=.5, worn='#8d8378', metal=.5, dirt='#6a4a33'),
    'glow': dict(colour='#d8620c', glow=.28, rough=.5, wear=.0, grain=.9, dust=0., dirt='#6a1400', dirty=.6),  # embers: brighter ones turn pale in the sun
    'hot': dict(colour='#f59418', glow=.42, rough=.4, wear=.0, grain=0., dust=0., dirty=0.),  # lamps and eyes
    'lava': dict(colour='#33201a', veins=(2.7, .028), light='#7a3404', rough=.75, wear=.0, dust=0.),  # molten slag under a crust
    'melt': dict(colour='#33201a', veins=(2.7, .062), light='#7a3404', rough=.7, wear=.0, dust=0.),  # the same slag where it is hottest
    'embers': dict(colour='#2a1d18', veins=(5.5, .022), light='#8a3c06', rough=.8, wear=.0, dust=0.),
    'gold': dict(colour='#e8a92c', rough=.36, wear=.6, worn='#fff0b8', metal=.35, dirt='#6a3f16', dust=.1, grain=.9),
    'ore': dict(colour='#f5ab24', glow=.03, rough=.36, wear=.6, worn='#fff0b8', metal=.35, dust=0., dirty=0., grain=.9),  # a load that is baked in the dark of a hopper
    'coal': dict(colour='#2c2929', rough=.40, wear=.8, worn='#7d7774'),
    'canvas': dict(colour='#8a7857', rough=.95, wear=.2, worn='#b3a283'),
    'deck': dict(colour='#3d3936', panel=(.92, .92), rivets=.10, rough=.60, metal=.15, wear=.8, worn='#a0968a', dirt='#6a4a33', dust=.4),
    'cobble': dict(colour='#6d655d', panel=(.42, .30), joint=.020, rough=.9, wear=.15, worn='#9a9186', dirt='#4c3a2b', grain=1., line=.85),
}
# the same plates on buildings: larger, with larger rivets
LARGE = {**PALETTE, **{k: {**PALETTE[k], 'panel': size, 'rivets': .115} for k, size in (('iron', (1.02, .66)), ('steel', (1.10, .72)), ('rust', (.96, .62)))}}


# kinds of parts that show their undersides while they move
TURNING = ('gun', 'wheel', 'steer', 'leg', 'shin', 'foot', 'sway', 'lid')


class Machine(Model):
    """A kit model that loses, before it is painted, every triangle that nobody can ever see: the others share its room in the picture.
    tumbles = kinds of parts that fly through the air when it is destroyed; they keep their undersides."""

    def __init__(self, name, palette, seed, tumbles=()):
        super().__init__(name, palette, seed); self.tumbles = tumbles

    def finish(self, size=512, **k):
        self.trim(); return super().finish(size, **k)

    def upright(self, part):
        """Whether the part always has its top side up."""
        while part >= 0:
            p = self.parts[part]
            if p['kind'] in TURNING or p['kind'] in self.tumbles or p['kind'] in ('spin', 'float') and abs(V(p['axis']).normalized().z) < .99: return False
            part = p['parent']
        return True

    def triangles(self, parts, pose=Matrix()):
        """Corners of all triangles of these parts, both halves, and whose they are: (solid, triangle)."""
        corners, owner = [np.empty((0, 3, 3))], []
        for i, q in enumerate(self.solids):
            if q['part'] not in parts: continue
            at = np.array([pose @ v.co for v in q['mesh'].vertices])[[tuple(f.vertices) for f in q['mesh'].polygons]]
            for side in (1, -1)[:1 + bool(q['half'])]: corners.append(at[:, ::side] * (side, 1, 1)); owner += [(i, f) for f in range(len(at))]
        return np.vstack(corners), owner

    def trim(self):
        """Looks from every triangle to the sky, down to 10 degrees above the horizon because things stand on slopes. What moves on its own is hidden only by itself, wheels also by the hull and the belts."""
        sky = [V((math.cos(a) * math.cos(e), math.sin(a) * math.cos(e), math.sin(e))) for up, n in ((10, 16), (30, 14), (50, 10), (70, 6), (89, 1)) for e in [math.radians(up)] for a in [2 * math.pi * (i + up / 90) / n for i in range(n)]]
        ball = sky + [V((d.x, d.y, -d.z)) for d in sky]; seen = [np.zeros(len(q['mesh'].polygons), bool) for q in self.solids]
        tree = lambda corners: BVHTree.FromPolygons(corners.reshape(-1, 3).tolist(), np.arange(len(corners) * 3).reshape(-1, 3).tolist(), all_triangles=True)
        still = [i for i, p in enumerate(self.parts) if p['kind'] in ('body', 'track')]; hull = tree(self.triangles(still)[0])
        for group in [still] + [[i] for i in range(len(self.parts)) if i not in still]:
            p = self.parts[group[0]]; ways = sky if self.upright(group[0]) else ball; poses, others = [Matrix()], []
            if p['kind'] in ('wheel', 'steer') and p['parent'] == 0:
                at = Matrix.Translation(p['pivot']); others = [hull]
                poses = [at @ Matrix.Rotation(turn, 4, 'Z') @ Matrix.Rotation(math.radians(roll), 4, 'X') @ at.inverted() for turn in ((-.55, 0, .55) if p['kind'] == 'steer' else (0,)) for roll in range(0, 360, 24)]
            for pose in poses:
                corners, owner = self.triangles(group, pose)
                if not owner: break
                own = tree(corners)
                if not others:   # large triangles of which only a corner shows: a picture from every third direction
                    for d in ways[::3]:
                        u = d.orthogonal().normalized(); w = d.cross(u); a, b = corners.reshape(-1, 3) @ np.array(u), corners.reshape(-1, 3) @ np.array(w); step = max(.02, np.ptp(a) / 200, np.ptp(b) / 200)
                        for x in np.arange(a.min() + step / 2, a.max(), step):
                            for y in np.arange(b.min() + step / 2, b.max(), step):
                                _, normal, hit, _ = own.ray_cast(u * x + w * y + d * 30, -d)
                                if hit is not None and normal.dot(d) > 0: i, f = owner[hit]; seen[i][f] = True
                for (a, b, c), (i, f) in zip(corners, owner):
                    if seen[i][f]: continue
                    a, b, c = V(a), V(b), V(c); normal = (b - a).cross(c - a)
                    if normal.length < 1e-9: continue
                    normal.normalize(); front = [d for d in ways if d.dot(normal) > .02]; k = min(7, math.ceil(max((b - a).length, (c - b).length, (a - c).length) / .05))
                    for u, v in [(.07, .07), (.86, .07), (.07, .86)] + [((x + 1 / 3) / k, (y + 1 / 3) / k) for x in range(k) for y in range(k - x)]:
                        at = a + (b - a) * u + (c - a) * v + normal * .002
                        if any(all(t.ray_cast(at, d)[0] is None for t in (own, *others)) for d in front): seen[i][f] = True; break
        families, twin, gone = {}, {}, 0
        for i, q in enumerate(self.solids): families.setdefault(i if q['twin'] is None else q['twin'], []).append(i)
        for family in families.values():   # copies share their texture, so they keep the same triangles
            hidden = np.flatnonzero(~np.any([seen[i] for i in family], 0)); shown = [i for i in family if seen[i].any()]
            for i in family: gone += (len(hidden) if i in shown else len(seen[i])) * (1 + bool(self.solids[i]['half']))
            for i in shown:
                twin[i] = None if i == shown[0] else shown[0]
                bm = bmesh.new(); bm.from_mesh(self.solids[i]['mesh']); bm.faces.ensure_lookup_table(); bmesh.ops.delete(bm, geom=[bm.faces[f] for f in hidden], context='FACES_ONLY'); bm.to_mesh(self.solids[i]['mesh']); bm.free()
        place = {i: n for n, i in enumerate(sorted(twin))}; self.solids = [{**self.solids[i], 'twin': place.get(twin[i])} for i in place]
        print(f'KIT {self.name}: {gone} triangles that nobody can see dropped')


class Seat:
    """A place with its own axes. seat(at, rot) gives the keywords for a solid built on it."""
    def __init__(self, at=(0, 0, 0), rot=(0, 0, 0)):
        self.m = self.matrix(at, rot)

    @staticmethod
    def matrix(at, rot):
        return Matrix.Translation(V(at)) @ Euler([math.radians(a) for a in rot]).to_matrix().to_4x4()

    def __call__(self, at=(0, 0, 0), rot=(0, 0, 0)):
        q = self.m @ self.matrix(at, rot); return dict(at=q.translation, rot=[math.degrees(a) for a in q.to_euler()])

    def point(self, p):
        return self.m @ V(p)

    def up(self):
        return self.m.to_3x3() @ V((0, 0, 1))


def wall(facing, at, lean=0):
    """A seat on a wall: x along it, y up, z outwards. facing 0 = right, 90 = front; lean = degrees the wall leans back."""
    return Seat(at, (90 - lean, 0, facing + 90))


def along(facing):
    """Coordinates of a wall that faces `facing` degrees: along the wall, outwards, up."""
    c, s = math.cos(math.radians(facing)), math.sin(math.radians(facing)); return lambda u, o, z: (o * c - u * s, o * s + u * c, z)


def slope(m, material, f, low, high, thick, **k):
    """A leaning plate on a wall: low and high = (from, to, outwards, z)."""
    m.hull(material, [f(u, o + t, z) for a, b, o, z in (low, high) for u in (a, b) for t in (0, thick)], **k)


def block(m, material, low, high, z0, z1, hole=None, bevel=0., **k):
    """A body between two outlines of equally many points, open below. What another body hides of its top costs texture:
    hole = outline (as many points) of that part, () = the whole top."""
    n = len(low); rows = [(low, z0), (high, z1)]
    if hole and bevel: rows = [(low, z0), (high, z1 - bevel), (inwards(high, bevel), z1)]; bevel = 0.  # by hand: around a hole the bevel modifier leaves slivers that ruin the texture
    faces = [[i + a, (i + 1) % n + a, (i + 1) % n + a + n, i + a + n] for a in range(0, n * (len(rows) - (not hole)), n) for i in range(n)] + ([list(range(n, 2 * n))] if hole is None else [])
    m.mesh(material, [(*p, z) for outline, z in rows + ([(hole, z1)] if hole else []) for p in outline], faces, bevel=bevel, **k)


def inwards(outline, d):
    """A counterclockwise outline with every side moved inwards by d."""
    out = []
    for i, p in enumerate(outline):
        a, b, c = V((*outline[i - 1], 0)), V((*p, 0)), V((*outline[(i + 1) % len(outline)], 0)); s, t = (b - a).normalized(), (c - b).normalized(); s, t = V((-s.y, s.x, 0)), V((-t.y, t.x, 0)); q = b + (s + t) * d / (1 + s.dot(t)); out.append((q.x, q.y))
    return out


def within(outline, x, y=None, dy=0.):
    """The same outline made smaller and moved along y: a hole for `block`."""
    return [(a * x, b * (y or x) + dy) for a, b in outline]


def body(m, material, profile, half, **k):
    """A side view (y, z) drawn out over the width, open between its last and its first point, where it stands on something."""
    n = len(profile); m.mesh(material, [(x, y, z) for x in (-half, half) for y, z in profile], [list(range(n))[::-1], list(range(n, 2 * n))] + [[i, i + n, i + n + 1, i + 1] for i in range(n - 1)], **k)


def square(r, cut=0., y=None):
    y = r if y is None else y
    if not cut: return [(r, -y), (r, y), (-r, y), (-r, -y)]
    return [(r, -y + cut), (r, y - cut), (r - cut, y), (-r + cut, y), (-r, y - cut), (-r, -y + cut), (-r + cut, -y), (r - cut, -y)]


def octagon(r, c=.414): return [(r, -r * c), (r, r * c), (r * c, r), (-r * c, r), (-r, r * c), (-r, -r * c), (-r * c, -r), (r * c, -r)]


def turned(m, material, outline, at=(0, 0, 0), start=0, span=360, sides=16, **k):
    """A closed outline (radius, height) turned about z: a ring, or a curved plate if span < 360."""
    full = span >= 360; n, rows = len(outline), sides if full else sides + 1
    turn = [math.radians(start + span * i / sides) for i in range(rows)]; verts = [(r * math.cos(a), r * math.sin(a), h) for a in turn for r, h in outline]
    faces = [[a * n + i, a * n + (i + 1) % n, (a + 1) % rows * n + (i + 1) % n, (a + 1) % rows * n + i] for a in range(sides) for i in range(n)]
    if not full: faces += [list(range(n))[::-1], list(range(n * sides, n * rows))]
    m.mesh(material, verts, faces, at=at, **k)


def gear(m, material, s, r, width, teeth, tooth, rim, start=90, **k):
    """A toothed ring about the z axis of the seat; r = tips of the teeth, the first tooth stands at `start` degrees."""
    pitch = 360 / teeth; outer = [(q, start + (i + d) * pitch) for i in range(teeth) for q, d in ((r - tooth, -.34), (r, -.20), (r, .20), (r - tooth, .34))]
    point = lambda q, a, z: (q * math.cos(math.radians(a)), q * math.sin(math.radians(a)), z); n = len(outer)
    verts = [point(q, a, z) for z in (-width / 2, width / 2) for q, a in outer] + [point(r - tooth - rim, a, z) for z in (-width / 2, width / 2) for q, a in outer]; faces = []
    for i in range(n):
        j = (i + 1) % n; faces += [[i, j, n + j, n + i], [n + i, n + j, 3 * n + j, 3 * n + i], [2 * n + j, 2 * n + i, 3 * n + i, 3 * n + j], [j, i, 2 * n + i, 2 * n + j]]
    m.mesh(material, verts, faces, **s(), **k)


def spike(m, at, h=.3, r=.05, rot=(0, 0, 0), sides=6, material='bare', **k):
    m.cyl(material, r, h, at, r2=.004, sides=sides, **(dict(rot=rot) if any(rot) else {}), **k)


def chimney(m, s, r, h, bands=(.35, .7), flare=1.28, sides=12, material='cast', **k):
    """Iron pipe on a flange, brass bands, a flared mouth with embers inside."""
    mouth = r * flare
    m.lathe(material, [(r * 1.42, 0), (r * 1.42, r * .30), (r * 1.10, r * .42), (r * .94, h - r * 1.0), (mouth, h - r * .62), (mouth, h), (mouth * .78, h), (r * .74, h - r * .9), (0, h - r * .9)], sides=sides, smooth=50, **s(), **k)
    m.cyl('glow', r * .52, .012, sides=8, **s((0, 0, h - r * .9)), **k)
    for q in bands: turned(m, 'brass', [(r * 1.0, -r * .14), (r * 1.16, -r * .10), (r * 1.16, r * .10), (r * 1.0, r * .14)], sides=sides, smooth=50, **s((0, 0, h * q)), **k)


def grille(m, s, w, h, bars=5, frame='iron', edge=.05, deep=.04, middle=False, bevel=.01, **k):
    """A furnace opening: light behind thick bars in a heavy frame; x along, y up, z outwards. middle: it stands on the middle line of the model."""
    side = dict(mirror=True) if middle else {}
    m.box('glow', (w, h, .012), **s(), **k)
    for i in range(bars):
        x = (i + .5) * w / bars - w / 2
        if middle and x < -1e-6: continue
        m.box('dark', (w / bars * .40, h, deep), **s((x, 0, deep / 2)), **(side if x > 1e-6 else {}), **k)
    for y in (-1, 1): m.box(frame, (w + 2 * edge, edge, deep * 1.7), **s((0, y * (h + edge) / 2, deep * .6)), bevel=bevel, **k)
    for x in (1,) if middle else (-1, 1): m.box(frame, (edge, h, deep * 1.7), **s((x * (w + edge) / 2, 0, deep * .6)), bevel=bevel, **side, **k)


def chain(m, a, b, sag=.1, link=.09, material='metal', **k):
    """Links hanging from a to b, every second one turned."""
    a, b = V(a), V(b); point = lambda t: a.lerp(b, t) - V((0, 0, sag * 4 * t * (1 - t))); length = sum((point((i + 1) / 16) - point(i / 16)).length for i in range(16)); n = max(2, round(length / link / .78))
    for i in range(n):
        d = point((i + 1) / n) - point(i / n); q = d.to_track_quat('Y', 'Z').to_euler(); e = [math.degrees(x) for x in q]
        size = (link * .55, link, link * .22) if i % 2 else (link * .22, link, link * .55); m.box(material, size, (point(i / n) + point((i + 1) / n)) / 2, rot=e, sym=False, **k)


def enamel(m, s, w, h, thick=.02, edge=.022, bolt=.012, **k):
    """A plate in team colour on a dark backing, bolted at the corners."""
    m.box('dark', (w + 2 * edge, h + 2 * edge, thick * .6), **s((0, 0, thick * .3)), **k); m.box('team', (w, h, thick), **s((0, 0, thick * .5)), bevel=min(.008, thick * .4), **k)
    if bolt: m.bolts('metal', [s.point((x * (w / 2 - bolt * 2.2), y * (h / 2 - bolt * 2.2), thick)) for x in (-1, 1) for y in (-1, 1)], bolt, up=s.up(), **k)


def around(m, first, count, **k):
    """Copies what was made since `first` to `count` equal places around the z axis."""
    m.repeat(first, turns=[360 * i / count for i in range(1, count)], **k)


def lamps(m, x, y, z, r=.07, **k):
    """Two headlamps in brass."""
    m.cyl('brass', r, r * 1.4, (x, y, z), axis='y', sides=12, bevel=.012, mirror=True, **k); m.cyl('hot', r * .70, .012, (x, y + r * 1.32, z), axis='y', sides=10, mirror=True, **k)


def skirts(m, x, plates, top, low, thick=.028, **k):
    """Plates hung over the running gear: (from, to, material)."""
    for y0, y1, material in plates:
        c = min(.11, (y1 - y0) * .3); m.hull(material, [(x + a, y, z) for a in (-thick / 2, thick / 2) for y, z in ((y0, top), (y1, top), (y0, low + .11), (y1, low + .11), (y0 + c, low), (y1 - c, low))], mirror=True, bevel=.009, **k)
        m.bolts('metal', [(x + thick / 2, y, top - .08) for y in (y0 + .08, y1 - .08)], .018, up=(1, 0, 0), mirror=True, **k)


def chest(m, material, size, at, **k):
    """A riveted box with an iron strap."""
    m.box(material, size, at, bevel=.014, **k); m.box('dark', (size[0] + .01, min(.036, size[1] * .2), size[2] + .008), at, **k)


def road_wheel(m, at, r, width, kind='steer'):
    """A tyre with heavy lugs on an iron hub, one on each side."""
    w = m.part('wheel', kind, at, 0, (1, 0, 0), r); gear(m, 'rubber', Seat(at, (0, 90, 0)), r, width, 11, r * .12, r * .34, part=w, mirror=True)
    m.lathe('steel', [(0, width * .30), (r * .20, width * .30), (r * .54, width * .44), (r * .60, width * .44), (r * .60, -width * .3)], at, axis='x', sides=11, part=w, mirror=True, smooth=50); m.cyl('brass', r * .17, width * .28, V(at) + V((width * .28, 0, 0)), axis='x', sides=8, bevel=.01, part=w, mirror=True)
    return w


def de_tank():
    m = Machine('de_tank', PALETTE, 4, tumbles=('turret',))
    m.tracks(.72, .52, [(y, .245) for y in (-.66, -.20, .26)], .200, idler=[(-1.00, .42, .190), (.80, .47, .200)])
    # hull
    body(m, 'dark', [(.80, .16), (1.00, .36), (1.00, .62), (-1.12, .62), (-1.10, .30), (-.92, .16)], .452)
    body(m, 'iron', [(-1.20, .52), (-1.22, .74), (-1.12, .86), (.34, .86), (.98, .64), (1.02, .48)], .455, bevel=.014)
    g = Seat((0, .66, .750), (-19, 0, 0)); m.box('steel', (.74, .50, .045), **g((0, .01, .012)), bevel=.012); m.bolts('metal', [g.point((.32, y, .034)) for y in (-.18, .01, .20)], .018, up=g.up(), mirror=True)
    m.hull('iron', [g.point(p) for p in ((-.17, -.16, .02), (.17, -.16, .02), (-.17, .14, .02), (.17, .14, .02), (-.14, -.14, .105), (.14, -.14, .105), (-.14, .06, .105), (.14, .06, .105))], bevel=.010); m.box('hot', (.22, .02, .035), **g((0, .118, .070), (-28, 0, 0)))
    lamps(m, .34, .95, .66, .074)
    # dozer blade: a curved iron jaw
    m.prism('rust', [(1.295, .05), (1.235, .13), (1.200, .25), (1.195, .38), (1.222, .51), (1.290, .63), (1.235, .65), (1.165, .53), (1.140, .38), (1.142, .24), (1.18, .10), (1.24, .035)], .96, bevel=.006)
    m.prism('bare', [(1.308, .045), (1.248, .132), (1.214, .232), (1.196, .230), (1.222, .12), (1.28, .035)], .94); m.tube('steel', [(-.98, 1.262, .645), (.98, 1.262, .645)], .034, sides=8)
    m.prism('iron', [(1.31, .03), (1.35, .22), (1.315, .68), (1.17, .71), (1.10, .42), (1.15, .04)], .026, x=.970, mirror=True, bevel=.009)
    for x in (.135, .405, .675): m.hull('bare', [(x + a, y, z) for a in (-.085, .085) for y, z in ((1.22, .17), (1.235, .02), (1.30, .12), (1.30, .015))] + [(x + a, 1.41, z) for a in (-.024, .024) for z in (.012, .038)], mirror=True)
    m.hull('bare', [(.90 + a, y, z) for a in (-.06, .06) for y, z in ((1.22, .17), (1.235, .02), (1.30, .12), (1.30, .015))] + [(.91 + a, 1.41, z) for a in (-.022, .022) for z in (.012, .038)], mirror=True)
    m.box('dark', (.10, .26, .14), (.30, 1.06, .36), mirror=True, bevel=.01); m.cyl('bare', .032, .22, (.15, .96, .46), axis='y', sides=8, mirror=True)
    # armour over the belts: they lie open in front and behind
    m.prism('iron', [(-1.13, .735), (-1.16, .800), (.34, .800), (.46, .745), (.46, .705), (.32, .735)], .280, x=.72, mirror=True, bevel=.012); m.box('bare', (.56, .035, .05), (.72, .465, .725), mirror=True, bevel=.010)
    m.hull('team', [(x, y, z) for z, a, b in ((.80, 0, 0), (.858, .035, .04)) for x in (.515 + a, .975 - a) for y in (-.50 + b, .19 - b)], mirror=True, bevel=.009); m.bolts('metal', [(x, y, .857) for x in (.580, .910) for y in (-.42, .11)], .018, mirror=True); m.box('dark', (.50, .73, .02), (.745, -.155, .806), mirror=True)
    m.box('bare', (.30, .04, .016), (.745, .275, .806), mirror=True); m.box('bare', (.30, .04, .016), (.745, .345, .800), rot=(-8, 0, 0), mirror=True)
    skirts(m, .998, ((-1.10, -.76, 'rust'), (-.74, -.36, 'iron'), (-.34, .04, 'steel'), (.06, .42, 'iron')), .77, .33); chest(m, 'rust', (.34, .24, .09), (.76, -.68, .840), mirror=True)
    for x in (.62, .84): spike(m, (x, .40, .77), .22, .042, (-62, 0, 0), mirror=True)
    # engine deck: furnace between two chimneys
    grille(m, Seat((0, -.885, .862)), .54, .32, 6, 'steel', .06, .024, middle=True)
    chimney(m, Seat((.78, -1.03, .79), (6, 5, 0)), .108, .64, (.32, .60), sides=12, mirror=True); m.tube('brass', [(.36, -1.12, .82), (.50, -1.15, .90), (.64, -1.12, .90), (.74, -1.05, .87)], .038, sides=8, mirror=True)
    m.box('steel', (.84, .08, .14), (0, -1.21, .68), bevel=.014)
    for s in (-1, 1): m.mark('exhaust', (s * .84, -1.10, 1.44), aim=(0, -.2, 1))
    # turret: a round casting with a riveted collar
    t = m.part('turret', 'turret', (0, 0, .86)); m.cyl('dark', .47, .05, (0, 0, .85), sides=20, part=t)
    m.lathe('cast', [(.50, 0), (.550, .05), (.545, .17), (.485, .28), (.345, .36), (.15, .395), (0, .40)], (0, 0, .885), sides=20, part=t, smooth=60)
    turned(m, 'steel', [(.53, .025), (.588, .038), (.588, .130), (.53, .145)], (0, 0, .885), sides=20, part=t); first = m.count(); m.bolts('metal', [(.588, 0, .970)], .019, up=(1, 0, 0), part=t, sym=False); around(m, first, 14)
    turned(m, 'team', [(.570, .165), (.508, .292), (.355, .386), (.345, .355), (.485, .262), (.535, .155)], (0, 0, .885), -74, 100, 7, part=t, mirror=True, bevel=.006)
    m.hull('iron', [(x, y, z) for x in (-.39, .39) for y, z in ((.28, .92), (.56, .92), (.26, 1.22), (.42, 1.26))] + [(x, .59, z) for x in (-.36, .36) for z in (.94, 1.08)], part=t, bevel=.018)
    m.hull('steel', [(x, y, z) for x in (-.34, .34) for y, z in ((.555, 1.115), (.415, 1.268), (.585, 1.125), (.445, 1.288))], part=t, bevel=.009); m.bolts('metal', [(.29, .55, 1.17), (.29, .485, 1.24), (0, .55, 1.17)], .017, up=(0, .75, .65), part=t, mirror=True)
    m.cyl('steel', .175, .10, (-.14, -.13, 1.250), sides=14, part=t, bevel=.014, sym=False); m.cyl('iron', .130, .04, (-.14, -.13, 1.350), sides=12, part=t, bevel=.012, sym=False); m.box('bare', (.05, .20, .024), (-.14, -.13, 1.398), part=t, sym=False)
    for a in (40, 90, 140): m.box('hot', (.07, .02, .034), (-.14 + .172 * math.cos(math.radians(a)), -.13 + .172 * math.sin(math.radians(a)), 1.305), rot=(0, 0, a - 90), part=t, sym=False)
    m.lathe('brass', [(.055, 0), (.055, .05), (.09, .06), (.09, .085), (.045, .11), (0, .11)], (.18, -.22, 1.23), sides=12, part=t)
    m.box('rust', (.56, .20, .22), (0, -.615, 1.04), part=t, bevel=.016, taper=(.02, .01)); m.box('dark', (.06, .21, .23), (.15, -.615, 1.04), part=t, mirror=True); m.tube('canvas', [(-.27, -.615, 1.190), (.27, -.615, 1.190)], .062, sides=8, part=t)
    # twin guns
    q = m.part('guns', 'gun', (0, .36, 1.10), t, (1, 0, 0), .12); m.cyl('cast', .155, .10, (.185, .52, 1.10), axis='y', sides=14, part=q, mirror=True, bevel=.014)
    m.lathe('gun', [(.128, 0), (.128, .13), (.106, .16), (.102, .37), (.122, .39), (.130, .41), (.130, .49), (.118, .51), (.082, .51), (.078, .36)], (.185, .61, 1.10), axis='y', sides=14, part=q, mirror=True)
    turned(m, 'brass', [(.10, 0), (.118, .006), (.118, .042), (.10, .048)], (.185, .84, 1.10), sides=14, part=q, mirror=True, rot=(-90, 0, 0))
    for s in (-1, 1): m.mark('muzzle', (s * .185, 1.13, 1.10), q)
    m.mark('smoke', (0, -.8, .95)); return m


def nugget(m, at, r, material='gold', flat=.8, **k):
    """A lump of ore."""
    q = m.random; m.hull(material, [(at[0] + r * math.cos(a) * math.cos(b), at[1] + r * math.sin(a) * math.cos(b), at[2] + r * flat * math.sin(b)) for a, b in ((q.uniform(0, 6.28), math.asin(q.uniform(-1, 1))) for _ in range(11))], sym=False, smooth=10, **k)


def heap(m, material, at, r, h, lumps=14, room=None, **k):
    """A pile of coal or ore: a low mound with lumps all over it; room = half width and half depth of the box it lies in."""
    q = m.random; ring = lambda s, z: [(at[0] + r * s * math.cos(.785 * i + z) * q.uniform(.9, 1), at[1] + r * s * math.sin(.785 * i + z) * q.uniform(.9, 1), at[2] + h * z) for i in range(8)]
    m.loft(material, [ring(1, 0), ring(.72, .36), ring(.34, .62)], sym=False, smooth=10, **k)
    for i in range(lumps):
        a, d, size = 2.4 * i + q.uniform(-.3, .3), math.sqrt((i + .4) / lumps) * .88, r * q.uniform(.22, .36); x, y = r * d * math.cos(a), r * d * math.sin(a)
        if room: x, y = (max(size - w, min(w - size, v)) for v, w in zip((x, y), room))
        nugget(m, (at[0] + x, at[1] + y, at[2] + h * (.66 - .60 * d * d)), size, material, **k)


def de_worker():
    m = Machine('de_worker', PALETTE, 6)
    m.tracks(.77, .46, [(y, .215) for y in (-.92, -.50, -.08)], .170, idler=[(-1.16, .37, .165), (.36, .38, .170)])
    body(m, 'dark', [(.10, .16), (.28, .34), (.28, .72), (-1.32, .72), (-1.30, .30), (-1.12, .16)], .505)
    # fenders in team colour
    m.prism('iron', [(-1.36, .625), (-1.38, .690), (.18, .690), (.34, .630), (.34, .595), (.16, .630)], .255, x=.765, mirror=True, bevel=.011); m.box('bare', (.51, .035, .05), (.765, .345, .612), mirror=True, bevel=.010)
    m.hull('team', [(x, y, z) for z, d in ((.69, 0), (.735, .03)) for x in (.655 + d, .995 - d) for y in (-1.32 + d, -.18 - d)], mirror=True, bevel=.009); m.bolts('metal', [(.945, y, .734) for y in (-1.25, -.75, -.25)], .017, mirror=True)
    skirts(m, 1.012, ((-1.30, -.90, 'iron'), (-.88, -.48, 'rust'), (-.46, -.06, 'iron'), (-.04, .30, 'steel')), .66, .27)
    # hopper: four leaning walls with ribs and a steel rim
    m.hull('rust', [(x, y, .70) for x in (.46, .51) for y in (-.86, .12)] + [(x, y, 1.26) for x in (.61, .66) for y in (-.94, .20)], mirror=True, bevel=.008); m.box('dark', (1.10, 1.0, .02), (0, -.39, .84))
    for low, high, t in ((.12, .20, -.05), (-.86, -.94, .05)): m.hull('rust', [(x, y, .70) for x in (-.50, .50) for y in (low, low + t)] + [(x, y, 1.26) for x in (-.65, .65) for y in (high, high + t)], bevel=.008)
    m.box('steel', (.10, 1.26, .085), (.64, -.37, 1.275), mirror=True, bevel=.014); m.box('steel', (1.18, .10, .080), (0, .175, 1.275), bevel=.014); m.box('steel', (1.18, .10, .080), (0, -.915, 1.275), bevel=.014)
    for y in (-.66, -.37, -.08): m.hull('iron', [(x, y + a, z) for a in (-.035, .035) for x, z in ((.50, .74), (.56, .74), (.625, 1.23), (.685, 1.23))], mirror=True, bevel=.008)
    # the ore rises in it
    load = m.part('load', 'door', (0, -.37, .5), axis=(0, 0, 1), value=.74); block(m, 'ore', square(.49, 0, .48), square(.49, 0, .48), .25, .35, at=(0, -.37, 0), part=load, sym=False); heap(m, 'ore', (0, -.37, .30), .48, .54, 20, room=(.48, .47), part=load)
    # boiler with the chimney across the back
    m.lathe('cast', [(0, -.60), (.13, -.59), (.22, -.53), (.255, -.44), (.255, .44), (.22, .53), (.13, .59), (0, .60)], (0, -1.17, .93), axis='x', sides=16, smooth=50)
    for x in (.42, .16): turned(m, 'brass', [(.24, -.024), (.275, -.020), (.275, .020), (.24, .024)], sides=16, mirror=True, smooth=50, **Seat((x, -1.17, .93), (0, 90, 0))())
    chimney(m, Seat((.29, -1.17, 1.13), (4, 0, 0)), .115, .67, (.34, .62), sym=False); m.mark('exhaust', (.29, -1.22, 1.80), aim=(0, -.2, 1))
    m.lathe('brass', [(.05, 0), (.05, .06), (.085, .07), (.085, .10), (.04, .13), (0, .13)], (-.29, -1.17, 1.16), sides=10); m.tube('brass', [(-.10, -1.17, 1.16), (-.10, -1.17, 1.27), (-.10, -1.02, 1.30)], .026, sides=6); m.box('steel', (.96, .07, .16), (0, -1.40, .62), bevel=.012)
    # driver on the left, crane on the right
    x, y, z = .80, .06, .93; m.box('iron', (.40, .44, .22), (x, y, .80), mirror=True, bevel=.014)
    m.hull('iron', [(a, b, c) for a in (-.99, -.63) for b, c in ((-.15, .90), (.28, .90), (.29, 1.10), (.17, 1.32), (-.15, 1.34))], bevel=.014, sym=False); m.box('team', (.41, .36, .035), (-.81, .005, 1.350), rot=(-3, 0, 0), bevel=.010, sym=False)
    m.box('hot', (.28, .016, .07), (-.81, .240, 1.205), rot=(28, 0, 0), sym=False); m.box('iron', (.34, .07, .022), (-.81, .255, 1.255), rot=(-10, 0, 0), bevel=.006, sym=False); m.box('hot', (.012, .20, .06), (-.995, .04, 1.20), sym=False)
    c = m.part('crane', 'sway', (x, y, z), axis=(0, 0, 1), value=11); m.cyl('iron', .125, .10, (x, y, z - .02), sides=12, bevel=.015, part=c); m.cyl('brass', .075, .16, (x, y, z + .06), sides=10, bevel=.01, part=c)
    arm = lambda a, b, w, h, mat: m.box(mat, (w, (V(b) - V(a)).length + .06, h), (V(a) + V(b)) / 2, rot=(math.degrees(math.atan2(b[2] - a[2], b[1] - a[1])), 0, 0), bevel=.010, part=c)
    arm((x, .03, 1.10), (x, .46, 1.62), .11, .13, 'team'); arm((x, .46, 1.62), (x, 1.22, 1.34), .08, .10, 'steel'); m.cyl('dark', .07, .17, (x - .085, .46, 1.62), axis='x', sides=10, part=c, bevel=.01)
    m.tube('metal', [(x, .16, 1.06), (x, .74, 1.48)], .026, sides=6, part=c); m.tube('brass', [(x, 1.20, 1.35), (x, 1.32, 1.26), (x, 1.33, 1.08)], [.036, .036, .022], sides=7, part=c); m.cyl('hot', .020, .03, (x, 1.33, 1.05), sides=6, part=c); m.mark('spark', (x, 1.33, 1.04), c, aim=(0, 0, -1))
    # bucket wheel between two arms
    y, z, r, half = .86, .70, .56, .475; w = m.part('wheel', 'spin', (0, y, z), axis=(1, 0, 0), value=.30); s = Seat((half, y, z), (0, 90, 0)); gear(m, 'iron', s, r, .055, 12, .075, .12, part=w, mirror=True)
    first = m.count(); m.box('rust', (.045, .09, .36), (half, y, z + .25), part=w, mirror=True, bevel=.008)
    for i in range(1, 6): m.repeat(first, rot=(60 * i, 0, 0), about=(0, y, z), last=first + 1)
    m.cyl('cast', .17, 1.18, (-.59, y, z), axis='x', sides=12, part=w); first = m.count(); up = lambda a, b: (y + a, z + b)
    m.prism('steel', [up(*q) for q in ((-.13, .625), (.02, .60), (.10, .51), (.13, .38), (.10, .20), (.06, .20), (.085, .38), (.06, .48), (0, .56), (-.12, .585))], half - .025, part=w)
    for x, side in ((0, {}), (.21, dict(mirror=True)), (.42, dict(mirror=True))): m.hull('bare', [(x + a, *up(-.08, b)) for a in (-.06, .06) for b in (.64, .575)] + [(x + a, *up(-.22, .62)) for a in (-.016, .016)], part=w, **side)
    last = m.count()
    for i in range(1, 8): m.repeat(first, rot=(45 * i, 0, 0), about=(0, y, z), last=last)
    m.hull('iron', [(x, a, b) for x in (.575, .775) for a, b in ((-.10, .71), (-.10, .92), (.40, .96), (y + .12, .80), (y + .14, .62), (y - .02, .56), (.42, .72))], mirror=True, bevel=.014)
    m.hull('team', [(x, a, b) for x in (.595, .755) for a, b in ((.32, .950), (.42, .965), (y + .02, .845), (.32, .972), (.42, .987), (y + .02, .868))], mirror=True, bevel=.006); m.cyl('brass', .105, .05, (.765, y, z), axis='x', sides=10, bevel=.012, mirror=True)
    for x in (-.25, .25): m.mark('smoke', (x, -1.1, 1.2))
    return m


def nozzle(m, at, length, r, part, **k):
    """A flame thrower: pipe, perforated brass jacket, scorched mouth with a pilot flame."""
    m.lathe('gun', [(r * .8, 0), (r * .8, length * .34), (r * 1.25, length * .36), (r * 1.25, length * .74), (r, length * .78), (r * 1.7, length), (r * 1.35, length), (r * .7, length * .82), (0, length * .82)], at, axis='y', sides=12, part=part, smooth=40, **k)
    turned(m, 'brass', [(r * 1.2, 0), (r * 1.5, .01), (r * 1.5, length * .20), (r * 1.2, length * .20 + .01)], sides=12, part=part, smooth=50, **Seat((at[0], at[1] + length * .42, at[2]), (-90, 0, 0))(), **k); m.cyl('glow', r * .9, .012, (at[0], at[1] + length * .86, at[2]), axis='y', sides=8, part=part, **k)


def de_buggy():
    m = Machine('de_buggy', PALETTE, 7, tumbles=('turret',))
    m.tracks(.55, .36, [(-.46, .185)], .140, idler=[(-.90, .27, .130), (-.02, .27, .130)]); road_wheel(m, (.595, .52, .275), .275, .28)
    body(m, 'dark', [(.80, .20), (.94, .34), (.94, .50), (-1.02, .50), (-1.00, .32), (-.88, .20)], .31); m.box('metal', (.62, .08, .08), (0, .52, .275))
    # bonnet: an open furnace, three pipes on each side
    m.hull('iron', [(x, y, z) for y, w, z in ((.16, .33, .80), (.94, .22, .61)) for x in (-w, w)] + [(x, y, .44) for y, w in ((.16, .36), (.98, .25)) for x in (-w, w)], bevel=.014)
    grille(m, Seat((0, .56, .712), (-13.7, 0, 0)), .28, .46, 4, 'steel', .055, .04, middle=True)
    for y in (.32, .49, .66): m.tube('brass', [(.22, y, .74 - .24 * (y - .16)), (.35, y - .02, .78 - .24 * (y - .16)), (.43, y - .11, .65)], .042, sides=6, mirror=True, smooth=60)
    m.tube('gun', [(.43, .60, .645), (.43, .14, .635), (.52, -.03, .56)], .050, sides=7, mirror=True, smooth=60)
    # ram of bright steel with long spikes
    m.hull('steel', [(x, y - d, z) for x, y, z in ((0, 1.02, .08), (0, .99, .53), (.72, .94, .10), (.72, .91, .46)) for d in (0, .06)], mirror=True, bevel=.012); m.hull('iron', [(x, y + .015 - d, z) for x, y, z in ((0, 1.005, .24), (0, 1.0, .36), (.73, .925, .23), (.73, .92, .33)) for d in (0, .05)], mirror=True, bevel=.008)
    for x, l in ((0, .30), (.24, .25), (.48, .25), (.67, .21)): spike(m, (x, .99 - x * .11, .295), l, .058, (-90, 0, -6 if x else 0), sides=7, **(dict(mirror=True) if x else {}))
    # driver behind a slit, carrying the turret
    m.hull('iron', [(x, y, z) for w, y, z in ((.38, .26, .46), (.38, -.36, .46), (.42, .22, .70), (.42, -.36, .70), (.33, .13, .87), (.33, -.34, .87)) for x in (-w, w)], bevel=.014); m.box('hot', (.44, .014, .055), (0, .192, .795), rot=(27, 0, 0)); m.box('steel', (.56, .08, .026), (0, .190, .850), rot=(-12, 0, 0), bevel=.007)
    # mudguards over the belts
    m.prism('iron', [(-1.02, .41), (-1.04, .465), (.00, .490), (.16, .41), (.16, .37), (.00, .44)], .205, x=.550, mirror=True, bevel=.010); m.box('team', (.30, .40, .024), (.565, -.62, .490), rot=(1.4, 0, 0), mirror=True, bevel=.007); m.bolts('metal', [(.67, y, .505) for y in (-.77, -.47)], .018, mirror=True)
    skirts(m, .742, ((-.98, -.56, 'rust'), (-.54, -.12, 'iron')), .45, .19, .022)
    # fuel: two banded tanks, team colour between the bands
    m.box('dark', (.70, .66, .10), (0, -.72, .51), bevel=.01); x, y, z = .222, -.73, .69; tank = lambda line, mat: m.lathe(mat, line, (x, y, z), axis='y', sides=14, mirror=True, smooth=50)
    tank([(.214, -.16), (.214, .16)], 'team'); tank([(0, -.34), (.11, -.33), (.185, -.27), (.212, -.16)], 'steel'); tank([(.212, .16), (.185, .27), (.11, .33), (0, .34)], 'steel')
    for q in (-.16, .16): turned(m, 'iron', [(.20, -.030), (.236, -.022), (.236, .022), (.20, .030)], sides=14, mirror=True, smooth=50, **Seat((x, y + q, z), (-90, 0, 0))())
    m.cyl('brass', .060, .04, (x, y, z + .195), sides=8, bevel=.012, mirror=True); m.tube('brass', [(.12, -.38, .68), (.12, -.30, .74)], .040, sides=6, mirror=True); chimney(m, Seat((.50, -.24, .47), (8, 6, 0)), .066, .44, (.55,), sides=9, mirror=True)
    for s in (-1, 1): m.mark('exhaust', (s * .55, -.31, .93), aim=(s * .1, -.2, 1))
    # turret: two fat flame throwers that pass over the tanks and chimneys
    z = .94; o = (0, -.10, z); m.cyl('iron', .32, z - .87, (0, -.10, .86), sides=18, bevel=.010); t = m.part('turret', 'turret', o); m.cyl('dark', .28, .04, (0, -.10, z - .01), sides=18, part=t); m.lathe('cast', [(.27, .02), (.295, .06), (.285, .14), (.21, .22), (.08, .255), (0, .255)], o, sides=18, part=t, smooth=60); turned(m, 'steel', [(.28, .03), (.32, .04), (.32, .09), (.28, .10)], o, sides=18, part=t, smooth=30)
    turned(m, 'team', [(.297, .115), (.285, .155), (.212, .232), (.20, .205), (.27, .145), (.28, .11)], o, -160, 140, 11, part=t, bevel=.005); m.cyl('steel', .085, .04, (0, -.12, z + .245), sides=10, part=t, bevel=.010)
    q = m.part('nozzles', 'gun', (0, .06, z + .13), t, (1, 0, 0), .04); m.box('iron', (.46, .16, .16), (0, .17, z + .13), part=q, bevel=.014); nozzle(m, (.140, .22, z + .13), .58, .060, q, mirror=True)
    for s in (-1, 1): m.mark('muzzle', (s * .140, .81, z + .13), q)
    m.mark('smoke', (0, .5, .75)); m.mark('smoke', (.2, -.7, .95)); return m


def flak(m, at, length, r, part, **k):
    """A short thick automatic gun: spring, barrel, flared mouth; it points along y."""
    m.lathe('gun', [(r * 1.5, 0), (r * 1.5, length * .16), (r, length * .19), (r * .94, length * .74), (r * 1.55, length * .80), (r * 1.65, length), (r * 1.20, length), (r * .7, length * .88), (0, length * .88)], sides=10, part=part, smooth=40, **at(), **k)
    turned(m, 'brass', [(r * .9, 0), (r * 1.32, .006), (r * 1.32, length * .06), (r * 1.05, length * .08), (r * 1.32, length * .10), (r * 1.32, length * .16), (r * .9, length * .17)], sides=10, part=part, smooth=30, **at((0, 0, length * .26)), **k)


def de_aa():
    m = Machine('de_aa', PALETTE, 8, tumbles=('turret',))
    m.tracks(.68, .42, [(y, .205) for y in (-.80, -.34)], .160, idler=[(-1.12, .33, .145), (.06, .33, .145)]); road_wheel(m, (.725, .80, .300), .300, .30)
    body(m, 'dark', [(1.00, .22), (1.10, .34), (1.10, .56), (-1.22, .56), (-1.22, .34), (-1.10, .22)], .44); m.box('metal', (1.0, .08, .08), (0, .80, .30))
    # bonnet with a furnace nose, mudguards, low cab
    m.hull('iron', [(x, y, z) for w, y, z in ((.42, .50, .52), (.36, 1.12, .50), (.42, .50, .82), (.36, 1.08, .72), (.30, .50, .90), (.26, 1.04, .79)) for x in (-w, w)], bevel=.015); grille(m, wall(90, (0, 1.125, .60), 8), .42, .18, 6, 'steel', .05, .045, middle=True); lamps(m, .52, 1.02, .66, .075)
    m.box('steel', (.40, .42, .024), (0, .79, .856), rot=(-11.6, 0, 0), bevel=.008)
    for i in range(4): m.box('dark', (.30, .040, .03), (0, .65 + i * .09, .893 - i * .0185), rot=(-11.6, 0, 0))
    m.box('steel', (1.36, .08, .14), (0, 1.20, .38), bevel=.014); m.box('dark', (.10, .16, .10), (.30, 1.13, .38), mirror=True)
    for x in (.20, .55): spike(m, (x, 1.22, .38), .18, .052, (-90, 0, 0), sides=7, mirror=True)
    m.prism('team', [(1.12, .46), (1.00, .62), (.62, .64), (.50, .56), (.50, .60), (.60, .685), (1.02, .665), (1.15, .48)], .165, x=.715, mirror=True, bevel=.010); m.bolts('metal', [(x, y, .682 - (y - .6) * .048) for x in (.61, .82) for y in (.66, .96)], .018, mirror=True)
    m.hull('iron', [(x, y, z) for w, y, z in ((.86, .14, .50), (.86, .54, .50), (.86, .14, .72), (.86, .56, .72), (.72, .18, .91), (.72, .40, .92)) for x in (-w, w)], bevel=.016)
    m.box('hot', (.42, .014, .065), (.36, .496, .815), rot=(38, 0, 0), mirror=True); m.box('steel', (.54, .09, .026), (.36, .480, .872), rot=(-8, 0, 0), mirror=True, bevel=.008); m.box('hot', (.014, .16, .06), (.800, .30, .81), rot=(0, -35, 0), mirror=True)
    chimney(m, Seat((.80, .05, .56)), .072, .50, (.55,), sides=9, mirror=True)
    for s in (-1, 1): m.mark('exhaust', (s * .80, .05, 1.08), aim=(0, -.2, 1))
    # bed with low steel sides
    m.prism('iron', [(-1.26, .54), (-1.26, .62), (.14, .62), (.14, .54)], .87, bevel=.010); m.box('deck', (1.64, 1.28, .02), (0, -.56, .625))
    for y, mat in ((-.99, 'rust'), (-.56, 'steel'), (-.13, 'rust')): m.hull(mat, [(x, y + a, z) for a in (-.205, .205) for x, z in ((.835, .60), (.865, .60), (.885, .77), (.915, .77))], mirror=True, bevel=.008)
    m.prism('rust', [(-1.24, .60), (-1.21, .60), (-1.27, .77), (-1.30, .77)], .80, bevel=.010); m.box('steel', (.30, .035, .13), (0, -1.283, .69), rot=(-17, 0, 0), bevel=.01)
    # turret: four huge guns abreast, a riveted shield, a hood in team colour over the breeches
    plan = [(.57 * math.cos(math.pi * a / 11), .57 * math.sin(math.pi * a / 11)) for a in range(22)]; block(m, 'iron', plan, plan, .62, .79, at=(0, -.50, 0), smooth=30)
    c, i = math.cos(math.radians(24)), math.sin(math.radians(24)); o = (0, -.50, .78); t = m.part('turret', 'turret', o); m.cyl('dark', .58, .05, o, sides=22, part=t); turned(m, 'steel', [(.50, .04), (.60, .045), (.58, .10), (.50, .11)], o, sides=22, part=t, smooth=30)
    m.hull('iron', [(x, y, z) for x in (.52, .62) for y, z in ((-.84, .935), (-.18, .935), (-.68, 1.26), (-.38, 1.26))], part=t, mirror=True, bevel=.012); m.box('iron', (.08, .32, .10), (.57, -.51, .90), part=t, mirror=True); m.box('dark', (1.06, .60, .05), (0, -.50, .885), part=t)
    m.box('canvas', (.34, .18, .09), (0, -.98, .94), part=t, bevel=.025); m.box('rust', (.34, .05, .24), (0, -1.08, 1.06), rot=(14, 0, 0), part=t, bevel=.012); m.box('dark', (.10, .22, .10), (0, -.88, .86), part=t)
    p = (0, -.53, 1.13); g = m.part('guns', 'gun', p, t, (1, 0, 0), .07); s = Seat(p, (24 - 90, 0, 0)); m.box('iron', (1.02, .30, .40), **s((0, 0, .02)), part=g, bevel=.018)
    m.lathe('brass', [(.10, 0), (.165, .02), (.165, .11), (.11, .13), (.11, .15), (0, .15)], (.625, -.53, 1.13), axis='x', sides=14, part=g, mirror=True, smooth=40); m.cyl('dark', .05, .02, (.775, -.53, 1.13), axis='x', sides=8, part=g, mirror=True)
    m.hull('team', [s.point(v) for x, y, z in ((.50, -.15, -.17), (.50, -.15, .19), (.43, -.215, -.13), (.43, -.215, .15)) for v in ((x, y, z), (-x, y, z))], part=g, bevel=.010); m.bolts('metal', [s.point((.38, -.216, z)) for z in (-.08, .10)], .022, up=s.m.to_3x3() @ V((0, -1, 0)), part=g, mirror=True)
    first = m.count(); q = Seat(s.point((.128, 0, .18)), (24 - 90, 0, 0)); flak(m, q, .84, .074, g, mirror=True); last = m.count(); m.repeat(first, (.256, 0, 0), last=last)
    m.hull('steel', [s.point((a * x, y, z)) for a in (-1, 1) for x, y in ((.44, -.24), (.56, -.10), (.56, .14), (.42, .25)) for z in (.31, .345)], part=g, bevel=.010); m.hull('team', [s.point((x, y, z)) for x, y, a in ((.57, -.12, .315), (.57, .16, .315), (.80, -.04, .16), (.80, .16, .16)) for z in (a, a + .035)], part=g, mirror=True, bevel=.010)
    m.bolts('metal', [s.point((x, y, .346)) for x, y in ((.25, .20), (.50, .02), (.25, -.19))], .020, up=s.up(), part=g, mirror=True); m.bolts('metal', [s.point((0, y, .346)) for y in (-.19, .20)], .020, up=s.up(), part=g)
    for a, x in ((-1, .384), (1, .384), (-1, .128), (1, .128)): m.mark('muzzle', tuple(s.point((a * x, 0, 1.03))), g, aim=(0, c, i))
    m.mark('smoke', (0, .8, .9)); m.mark('smoke', (.4, -.9, .8)); return m


def screw(m, material, s, r0, r1, length, turns, height, thick, steps=14, **k):
    """A blade that winds up a cone along the z axis of the seat."""
    n = int(steps * turns); rings = []
    for i in range(n + 1):
        t = i / n; a = 2 * math.pi * turns * t; r = r0 + (r1 - r0) * t; h = height * (1 - .75 * t); z = length * t; d = thick * (1 - .6 * t) / 2
        rings.append([(q * math.cos(a), q * math.sin(a), z + e) for q, e in ((r * .96, -d), (r + h, -d * .25 + d), (r + h, d * .25 + d), (r * .96, d))])
    m.loft(material, rings, sym=False, smooth=60, **s(), **k)


def de_drill():
    m = Machine('de_drill', PALETTE, 9)
    m.tracks(.81, .54, [(y, .255) for y in (-1.02, -.54, -.06)], .210, idler=[(-1.31, .45, .195), (.42, .50, .200)])
    body(m, 'dark', [(.36, .18), (.56, .36), (.56, .84), (-1.46, .84), (-1.44, .34), (-1.24, .18)], .535)
    # sponsons over the belts
    m.prism('iron', [(-1.46, .755), (-1.50, .830), (.06, .830), (.20, .775), (.20, .735), (.04, .765)], .285, x=.805, mirror=True, bevel=.012); m.box('bare', (.57, .038, .05), (.805, .205, .755), mirror=True, bevel=.010)
    m.hull('team', [(x, y, z) for z, d in ((.83, 0), (.890, .038)) for x in (.60 + d, 1.06 - d) for y in (-.76 + d, .00 - d)], mirror=True, bevel=.010); m.bolts('metal', [(x, y, .889) for x in (.67, .99) for y in (-.68, -.08)], .019, mirror=True); chest(m, 'rust', (.36, .30, .16), (.83, -.96, .91), mirror=True); m.slats('metal', (.38, .22, .04), (.83, -1.29, .845), 4, frame='dark', mirror=True)
    skirts(m, 1.086, ((-1.42, -1.04, 'iron'), (-1.02, -.62, 'rust'), (-.60, -.20, 'iron'), (-.18, .18, 'steel')), .80, .36)
    # boiler in line with the drill
    c = (0, 0, .98); m.lathe('cast', [(0, -1.36), (.20, -1.35), (.36, -1.29), (.44, -1.18), (.44, .30), (.40, .38)], c, axis='y', sides=20, smooth=50)
    for y in (-1.12, -.44, .22): turned(m, 'steel' if y > -1 else 'brass', [(.43, -.035), (.475, -.028), (.475, .028), (.43, .035)], sides=20, smooth=50, **Seat((0, y, .98), (-90, 0, 0))())
    for y in (-.44, .22): m.bolts('metal', [(.475 * math.sin(math.radians(a)), y, .98 + .475 * math.cos(math.radians(a))) for a in (0,)], .020); m.bolts('metal', [(.475 * math.sin(math.radians(28)), y, .98 + .475 * math.cos(math.radians(28)))], .020, up=(.47, 0, .88), mirror=True); m.bolts('metal', [(.475 * math.sin(math.radians(58)), y, .98 + .475 * math.cos(math.radians(58)))], .020, up=(.85, 0, .53), mirror=True)
    grille(m, Seat((0, -.78, 1.415)), .34, .38, 5, 'steel', .06, .05, middle=True)
    m.box('iron', (.46, .50, .10), (0, -.78, 1.37), bevel=.012)
    chimney(m, Seat((.30, -1.20, 1.20), (8, 6, 0)), .115, .54, (.45,), mirror=True)
    for s in (-1, 1): m.mark('exhaust', (s * .36, -1.28, 1.76), aim=(0, -.2, 1))
    m.tube('brass', [(.36, -1.02, 1.20), (.52, -.86, 1.06), (.55, -.30, 1.02), (.55, .12, 1.02), (.44, .30, 1.04)], .034, sides=8, mirror=True)
    # driver on the boiler
    m.hull('iron', [(x, y, z) for w, y, z in ((.27, -.30, 1.30), (.27, .12, 1.30), (.24, -.30, 1.50), (.24, .09, 1.50), (.17, -.26, 1.60), (.17, .00, 1.60)) for x in (-w, w)], bevel=.014); m.box('hot', (.32, .014, .05), (0, .075, 1.525), rot=(42, 0, 0)); m.box('steel', (.42, .08, .024), (0, .04, 1.590), rot=(-14, 0, 0), bevel=.008); m.box('hot', (.014, .20, .045), (.232, -.10, 1.51), rot=(0, -20, 0), mirror=True); m.box('team', (.28, .22, .02), (0, -.14, 1.610), bevel=.006)
    # collar
    m.lathe('iron', [(.44, 0), (.56, .02), (.80, .16), (.80, .24), (.60, .24), (.50, .10)], (0, .30, .92), axis='y', sides=20, smooth=35)
    first = m.count(); m.bolts('bare', [(.70, .405, .92)], .030, up=(.45, -.75, 0), sym=False)
    for i in range(1, 12): m.repeat(first, rot=(0, 30 * i, 0), about=(0, .405, .92), last=first + 1)
    # the drill
    o = (0, .54, .92); d = m.part('drill', 'spin', o, axis=(0, 1, 0), value=1.5); s = Seat(o, (-90, 0, 0)); gear(m, 'metal', s, .82, .12, 18, .07, .16, part=d); m.lathe('cast', [(.70, .02), (.72, .07), (.68, .12), (.30, .70), (.075, 1.08), (.02, 1.22), (0, 1.235)], sides=18, part=d, smooth=40, **s())
    first = m.count(); screw(m, 'bare', Seat((0, .66, .92), (-90, 0, 0)), .665, .085, .94, 2.6, .105, .13, 15, part=d)
    m.repeat(first, rot=(0, 180, 0), about=o); m.mark('muzzle', (0, 1.77, .92), d)
    m.mark('smoke', (0, -.6, 1.4)); m.mark('smoke', (.7, -1.0, 1.0)); return m


def coil(m, material, s, r, length, turns, wire, **k):
    """A spring along the z axis of the seat."""
    n = int(turns * 8); m.tube(material, [(r * math.cos(math.pi / 4 * i), r * math.sin(math.pi / 4 * i), length * i / n) for i in range(n + 1)], wire, sides=4, smooth=60, **s(), **k)


def shell(m, at, r=.10, h=.38, body='brass', **k):
    """A mortar shell standing on its base."""
    m.lathe(body, [(r * .92, 0), (r, h * .05), (r, h * .55), (r * .94, h * .58)], at, sides=10, smooth=50, **k); m.lathe('rust', [(r * .96, h * .56), (r * .78, h * .78), (r * .32, h * .97), (0, h)], at, sides=10, smooth=50, **k); m.cyl('dark', r * 1.06, h * .06, V(at) + V((0, 0, h * .42)), sides=10, **k)


def de_hammer():
    m = Machine('de_hammer', PALETTE, 10, tumbles=('turret',))
    m.tracks(.83, .52, [(y, .245) for y in (-.98, -.42, .14)], .200, idler=[(-1.28, .42, .190), (.78, .46, .200)])
    body(m, 'dark', [(.78, .17), (1.02, .36), (1.02, .70), (-1.44, .70), (-1.42, .34), (-1.20, .17)], .565)
    body(m, 'iron', [(-1.44, .60), (-1.46, .80), (.56, .80), (1.08, .60), (1.12, .46)], .568, bevel=.014)
    g = Seat((0, .80, .704), (-21, 0, 0)); enamel(m, g, .82, .42, .035, .03, .020); m.hull('iron', [g.point(p) for p in ((-.15, -.10, .02), (.15, -.10, .02), (-.15, .16, .02), (.15, .16, .02), (-.12, -.08, .14), (.12, -.08, .14), (-.12, .08, .14), (.12, .08, .14))], bevel=.010); m.box('hot', (.20, .02, .035), **g((0, .138, .078), (-28, 0, 0)))
    lamps(m, .44, 1.04, .62, .072); m.box('bare', (1.06, .07, .12), (0, 1.14, .44), bevel=.014)
    for x in (.18, .44): spike(m, (x, 1.16, .44), .18, .050, (-90, 0, 0), sides=8, mirror=True)
    # armour over the belts
    m.prism('iron', [(-1.48, .72), (-1.51, .79), (.36, .79), (.50, .735), (.50, .695), (.34, .725)], .280, x=.825, mirror=True, bevel=.012); m.box('bare', (.56, .036, .05), (.825, .505, .715), mirror=True, bevel=.010)
    skirts(m, 1.090, ((-1.44, -1.02, 'rust'), (-1.00, -.56, 'iron'), (-.54, -.10, 'steel'), (-.08, .44, 'iron')), .76, .34); m.hull('steel', [(x, y, z) for z, d in ((.79, 0), (.83, .025)) for x in (.64 + d, 1.05 - d) for y in (-.06 + d, .32 - d)], mirror=True, bevel=.008); m.hull('team', [(x, y, z) for z, d in ((.79, 0), (.83, .025)) for x in (.64 + d, 1.05 - d) for y in (-.49 + d, -.09 - d)], mirror=True, bevel=.008); m.bolts('metal', [(x, y, .828) for x in (.71, .98) for y in (-.42, -.16, .0, .26)], .018, mirror=True)
    chest(m, 'rust', (.34, .34, .15), (.88, -.92, .86), mirror=True)
    # spades that hold it when it fires
    m.hull('steel', [(x, y, z) for x in (.22, .46) for y, z in ((-1.40, .60), (-1.48, .60), (-1.40, .40), (-1.66, .20), (-1.60, .16))] + [(x, -1.70, .02) for x in (.30, .38)], mirror=True, bevel=.012)
    # shells ready on the back
    m.box('iron', (1.10, .46, .05), (0, -1.20, .82), bevel=.010); first = m.count(); shell(m, (.14, -1.32, .84), .105, .40, mirror=True); last = m.count(); m.repeat(first, (.27, 0, 0), last=last); m.repeat(first, (0, .23, 0), last=last); m.repeat(first, (.27, .23, 0), last=last)
    for y in (-1.445, -.965): m.box('bare', (1.08, .03, .035), (0, y, 1.0), bevel=.006); m.box('iron', (.05, .05, .20), (.53, y, .92), mirror=True, bevel=.006)
    # chimney on the left, crane on the right
    chimney(m, Seat((-.86, -1.30, .79), (6, -4, 0)), .125, .84, (.35, .62), sym=False); m.mark('exhaust', (-.92, -1.39, 1.64), aim=(0, -.2, 1))
    c = m.part('crane', 'sway', (.90, -.62, .79), axis=(0, 0, 1), value=9); m.cyl('iron', .12, .10, (.90, -.62, .785), sides=12, part=c, bevel=.014); m.box('rust', (.10, .10, .92), (.90, -.62, 1.32), part=c, bevel=.010); m.hull('steel', [(.90 + x, -.62 + y, z) for x, y in ((.05, .05), (.05, -.05), (-.05, .05), (-.05, -.05)) for z in (1.72, 1.82)] + [(.34 + x, -1.10 + y, z) for x, y in ((.03, .03), (-.03, -.03)) for z in (1.78, 1.86)], part=c, bevel=.008)
    m.tube('metal', [(.88, -.64, 1.36), (.60, -.88, 1.76)], .026, sides=6, part=c); m.cyl('brass', .05, .08, (.34, -1.14, 1.80), axis='y', sides=8, part=c); chain(m, (.34, -1.10, 1.80), (.34, -1.10, 1.52), 0, .075, part=c); shell(m, (.34, -1.10, 1.28), .085, .27, part=c, sym=False)
    # turntable with sloped shields
    o = (0, -.08, .80); t = m.part('turret', 'turret', o); m.cyl('dark', .70, .06, (0, -.08, .79), sides=22, part=t); plan = [(.66 * math.cos(math.pi * a / 11), .66 * math.sin(math.pi * a / 11)) for a in range(22)]; block(m, 'steel', plan, plan, .845, .915, at=(0, -.08, 0), part=t, bevel=.016); m.cyl('dark', .36, .012, (0, -.14, .915), sides=16, part=t)
    m.hull('iron', [(x, y, z) for y0, y1, x, z in ((-.66, .44, .40, .91), (-.62, .42, .70, .91), (-.50, .24, .42, 1.34), (-.50, .24, .34, 1.34)) for y in (y0, y1)] + [(.34, y, .91) for y in (-.62, .40)], part=t, mirror=True, bevel=.014)
    m.hull('team', [(x + d, y, z + d * .6) for d in (.004, .036) for y0, y1, x, z in ((-.55, .35, .690, .945), (-.44, .18, .445, 1.315)) for y in (y0, y1)], part=t, mirror=True, bevel=.008); m.bolts('metal', [(.675, y, 1.0) for y in (-.46, -.10, .26)] + [(.500, y, 1.275) for y in (-.38, .12)], .020, up=(.84, 0, .54), part=t, mirror=True)
    m.box('bare', (.09, .86, .06), (.38, -.12, 1.365), part=t, mirror=True, bevel=.012); m.cyl('cast', .080, .34, (.38, -.66, 1.20), axis='y', sides=10, part=t, mirror=True, bevel=.012)
    # the mortar slides back on the rails
    q = m.part('mortar', 'gun', (0, .0, 1.26), t, (1, 0, 0), .32); tilt = 36; s = Seat((0, .0, 1.26), (tilt - 90, 0, 0))
    m.lathe('gun', [(0, -.33), (.17, -.31), (.29, -.21), (.345, -.06), (.345, .08), (.305, .12), (.295, .50), (.245, .50), (.245, .16), (0, .16)], sides=20, smooth=40, part=q, **s()); turned(m, 'bare', [(.285, .46), (.335, .47), (.380, .53), (.380, .69), (.350, .735), (.262, .735), (.245, .60), (.245, .46)], sides=20, smooth=40, part=q, **s())
    turned(m, 'steel', [(.29, .15), (.345, .16), (.345, .25), (.29, .26)], sides=20, smooth=40, part=q, **s()); turned(m, 'brass', [(.29, .33), (.325, .335), (.325, .375), (.29, .38)], sides=20, smooth=40, part=q, **s())
    m.cyl('brass', .11, .92, (-.46, .0, 1.26), axis='x', sides=12, part=q, bevel=.014); m.box('iron', (.09, .30, .20), (.38, -.02, 1.26), part=q, mirror=True, bevel=.014); m.cyl('bare', .040, .36, (.38, -.46, 1.20), axis='y', sides=8, part=q, mirror=True)
    coil(m, 'bare', Seat(s.point((.17, .345, .14)), (tilt - 90, 0, 0)), .055, .37, 5, .018, part=q, mirror=True); m.cyl('brass', .026, .40, part=q, mirror=True, sides=6, **s((.17, .345, .13)))
    ci, si = math.cos(math.radians(tilt)), math.sin(math.radians(tilt)); m.mark('muzzle', (0, .73 * ci, 1.26 + .73 * si), q, aim=(0, ci, si)); m.mark('smoke', (0, -1.1, 1.0)); m.mark('smoke', (.7, .1, .9)); return m


def de_walker():
    m = Machine('de_walker', PALETTE, 11)
    # hips
    m.box('iron', (.86, .52, .34), (0, 0, 1.36), bevel=.02, taper=(.08, .04)); m.cyl('dark', .30, 1.10, (-.55, 0, 1.36), axis='x', sides=16); m.cyl('dark', .36, .14, (0, 0, 1.50), sides=16)
    # a leg: thigh, shin, foot
    x, hip, knee, ankle = .74, V((.62, 0, 1.36)), V((.74, .20, .84)), V((.74, -.02, .24)); l = m.part('thigh', 'leg', hip, axis=(1, 0, 0)); k = dict(part=l, mirror=True)
    gear(m, 'steel', Seat((.60, 0, 1.36), (0, 90, 0)), .33, .10, 12, .05, .20, **k); m.cyl('brass', .14, .10, (.62, 0, 1.36), axis='x', sides=10, bevel=.02, **k)
    m.hull('iron', [(x + a, b, c) for a in (-.15, .17) for b, c in ((-.20, 1.40), (.16, 1.50), (.22, 1.42), (.38, .92), (.30, .74), (.08, .74), (-.06, 1.02))], bevel=.018, **k); m.hull('rust', [(x + .15 + a, b, c) for a in (0, .06) for b, c in ((-.12, 1.36), (.12, 1.42), (.28, .94), (.10, .86))], bevel=.012, **k)
    m.cyl('metal', .055, .52, (x - .02, -.13, 1.36), axis='z', rot=(192, 0, 0), sides=8, **k)
    n = m.part('shin', 'shin', knee, l, (1, 0, 0)); k = dict(part=n, mirror=True); m.cyl('steel', .175, .44, knee - V((.22, 0, 0)), axis='x', sides=14, bevel=.02, **k); spike(m, knee + V((0, .12, .02)), .42, .10, (-80, 0, 0), sides=8, **k)
    m.hull('iron', [(x + a, b, c) for w, b, c in ((.13, .10, .82), (.13, .32, .80), (.21, .26, .62), (.21, -.02, .60), (.18, .10, .24), (.18, -.16, .24)) for a in (-w, w)], bevel=.018, **k)
    m.hull('team', [(x + a, b, c) for w, b, c in ((.12, .315, .78), (.17, .295, .62), (.14, .150, .30), (.12, .350, .77), (.17, .335, .61), (.14, .190, .29)) for a in (-w, w)], bevel=.010, **k)
    m.cyl('cast', .06, .30, (x + .10, -.10, .66), rot=(172, 0, 0), sides=8, **k)
    f = m.part('foot', 'foot', ankle, n, (1, 0, 0)); k = dict(part=f, mirror=True); m.cyl('metal', .12, .40, ankle - V((.20, 0, 0)), axis='x', sides=10, bevel=.015, **k)
    m.hull('iron', [(x + a, b, c) for w, b, c in ((.24, -.34, 0), (.30, .30, 0), (.24, -.34, .08), (.30, .30, .08), (.16, -.20, .24), (.18, .14, .24)) for a in (-w, w)], bevel=.016, **k)
    for a in (-.20, 0, .20): m.hull('bare', [(x + a + b, .26, c) for b in (-.075, .075) for c in (0, .15)] + [(x + a * 1.15 + b, .52 - abs(a) * .3, c) for b in (-.02, .02) for c in (0, .03)], bevel=.008, **k)
    # upper body: a stove with a mouth
    t = m.part('turret', 'turret', (0, 0, 1.56)); o = (0, -.03, 0); m.lathe('cast', [(.40, 1.58), (.58, 1.68), (.70, 1.86), (.72, 2.06), (.70, 2.30), (.60, 2.50), (.40, 2.63), (.16, 2.68), (0, 2.68)], o, sides=22, smooth=50, part=t)
    for z, r in ((1.90, .705), (2.32, .69)): turned(m, 'steel', [(r - .03, z - .045), (r + .035, z - .035), (r + .035, z + .035), (r - .03, z + .045)], o, sides=22, smooth=40, part=t)
    first = m.count(); m.bolts('metal', [(.725, -.03, 2.32)], .024, up=(1, 0, 0), part=t, sym=False)
    for i in range(1, 16): m.repeat(first, turns=(22.5 * i,), about=(0, -.03, 0), last=first + 1)
    e = wall(90, (0, .665, 2.06), 0); grille(m, e, .58, .26, 7, 'steel', .07, .07, middle=True, part=t, bevel=.014)
    for q in (.09, .27): spike(m, (q, .77, 1.90), .15, .045, (12, 0, 0), sides=4, part=t, mirror=True)
    m.hull('steel', [(a, b, c) for w, b, c in ((.40, .62, 1.94), (.36, .82, 1.95), (.36, .62, 1.80), (.30, .76, 1.82)) for a in (-w, w)], part=t, bevel=.014)
    m.hull('hot', [(a, b, c) for a, b, c in ((.10, .625, 2.395), (.36, .515, 2.46), (.36, .480, 2.52), (.10, .585, 2.455), (.10, .55, 2.395), (.36, .44, 2.46))], part=t, mirror=True); m.hull('steel', [(a, b, c) for a, b, c in ((.04, .64, 2.45), (.44, .47, 2.545), (.44, .40, 2.61), (.04, .54, 2.53), (.04, .52, 2.42), (.44, .36, 2.52))], part=t, mirror=True, bevel=.012)
    # shoulders in team colour
    m.hull('iron', [(x, y, z) for x, y, z in ((.50, -.30, 2.34), (.50, .30, 2.34), (1.22, -.28, 2.30), (1.22, .28, 2.30), (.50, -.30, 2.48), (.50, .30, 2.48), (1.20, -.26, 2.38), (1.20, .26, 2.38))], part=t, mirror=True, bevel=.016)
    m.hull('team', [(x, y, z) for x, y, z in ((.55, -.34, 2.47), (.55, .34, 2.47), (1.27, -.33, 2.35), (1.27, .33, 2.35), (.62, -.22, 2.60), (.62, .22, 2.60), (1.10, -.20, 2.54), (1.10, .20, 2.54))], part=t, mirror=True, bevel=.014); m.bolts('metal', [(1.18, y, 2.455) for y in (-.18, .18)], .024, up=(.8, 0, .6), part=t, mirror=True); spike(m, (.98, 0, 2.55), .26, .075, (0, 14, 0), sides=8, part=t, mirror=True)
    # chimneys, coal and a hatch
    chimney(m, Seat((.30, -.56, 2.24), (7, 5, 0)), .135, 1.04, (.42, .66), part=t, mirror=True); m.hull('rust', [(a, b, c) for w, b, c in ((.34, -.60, 1.86), (.40, -.98, 1.94), (.34, -.60, 2.20), (.42, -1.06, 2.24)) for a in (-w, w)], part=t, bevel=.014)
    m.hull('coal', [(a, b, c) for w, b, c in ((.36, -.68, 2.20), (.38, -1.00, 2.22), (.18, -.78, 2.34), (.16, -.94, 2.33)) for a in (-w, w)], part=t, smooth=10); turned(m, 'steel', [(.21, 2.58), (.32, 2.58), (.30, 2.72), (.22, 2.73)], o, sides=18, smooth=30, part=t, bevel=.010); m.cyl('glow', .22, .012, (0, -.03, 2.685), sides=14, part=t)
    for x in (0, .10): m.box('dark', (.045, .43 if x < .05 else .38, .04), (x, -.03, 2.71), part=t, **(dict(mirror=True) if x else {}))
    m.box('dark', (.43, .045, .045), (0, -.03, 2.71), part=t); strap = [(.70, 2.33), (.605, 2.505), (.42, 2.625), (.30, 2.66), (.30, 2.695), (.44, 2.665), (.635, 2.54), (.735, 2.35)]
    for a in (28, -32): turned(m, 'steel', strap, o, start=a - 6, span=12, sides=1, part=t, mirror=True, bevel=.010, smooth=25); m.bolts('metal', [(r * math.cos(math.radians(a)), r * math.sin(math.radians(a)) - .03, z) for r, z in ((.69, 2.445), (.54, 2.605))], .022, up=(math.cos(math.radians(a)), math.sin(math.radians(a)), 1.2), part=t, mirror=True)
    for s in (-1, 1): m.mark('exhaust', (s * .39, -.69, 3.30), t, aim=(0, -.1, 1))
    # one enormous cannon
    g = m.part('cannon', 'gun', (1.0, 0, 2.08), t, (1, 0, 0), .22); k = dict(part=g); m.lathe('gun', [(0, -.52), (.16, -.50), (.235, -.42), (.24, -.10), (.215, -.06), (.205, .40), (.18, .44), (.175, .88), (.215, .92), (.245, .96), (.245, 1.16), (.22, 1.20), (.15, 1.20), (.14, .96), (0, .96)], (1.0, 0, 2.08), axis='y', sides=18, smooth=40, **k)
    for y in (.04, .30): turned(m, 'brass', [(.20, -.03), (.235, -.024), (.235, .024), (.20, .03)], sides=18, smooth=40, part=g, **Seat((1.0, y, 2.08), (-90, 0, 0))())
    m.box('steel', (.54, .34, .30), (1.0, -.22, 2.08), bevel=.02, part=g); m.cyl('bare', .035, .74, (1.0, .08, 2.31), axis='y', sides=8, part=g); m.mark('muzzle', (1.0, 1.21, 2.08), g)
    # one iron claw
    a = m.part('arm', 'sway', (-.98, 0, 2.12), t, (1, 0, 0), 7); k = dict(part=a, sym=False); m.cyl('metal', .20, .30, (-1.14, 0, 2.12), axis='x', sides=14, bevel=.02, **k)
    fore = Seat((-1.0, .02, 2.10), (-90 - 20, 0, 0)); m.cyl('iron', .17, .46, sides=12, r2=.20, bevel=.02, **fore((0, 0, .02)), **k); turned(m, 'brass', [(.19, .40), (.23, .41), (.23, .47), (.19, .48)], sides=12, smooth=50, part=a, **fore()); m.cyl('metal', .055, .44, sides=8, **fore((0, -.19, .04)), **k); m.cyl('dark', .15, .12, sides=12, **fore((0, 0, .48)), **k)
    for axis, sign, at, bend, tip in (((0, 0, 1), 1, (.13, 0, .58), (.19, 0, 0), (.03, 0, .60)), ((0, 0, 1), -1, (-.13, 0, .58), (-.19, 0, 0), (-.03, 0, .60)), ((1, 0, 0), 1, (0, -.13, .58), (0, -.19, 0), (0, -.03, .58))):
        start = fore.point(at); j = m.part('claw', 'sway', start, a, axis, 13 * sign); m.horn('bare', start, start + (fore.m.to_3x3() @ V((tip[0] - at[0], tip[1] - at[1], tip[2]))), fore.m.to_3x3() @ V(bend), .095, .012, 6, 5, .8, .55, part=j, sym=False)
    m.mark('smoke', (0, .2, 2.7), t); m.mark('smoke', (.5, -.4, 2.5), t); return m


def propeller(m, at, r, value, blades=3, **k):
    """A spinner with broad iron blades, turning about y."""
    p = m.part('propeller', 'spin', at, axis=(0, 1, 0), value=value); s = Seat(at, (-90, 0, 0)); m.lathe('brass', [(r * .20, -.04), (r * .22, .02), (r * .15, .10), (0, .15)], sides=10, smooth=50, part=p, **s(), **k); first = m.count()
    m.hull('bare', [(at[0] + a, at[1] + b, at[2] + c) for a, b, c in ((-.035, -.02, r * .15), (.035, .02, r * .15), (-.075, -.016, r * .55), (.075, .016, r * .55), (-.055, -.008, r), (.055, .008, r), (-.035, .0, r * .15), (.035, .035, r * .15), (-.055, .006, r), (.055, .02, r), (-.075, 0, r * .55), (.075, .03, r * .55))], part=p, **k)
    for i in range(1, blades): m.repeat(first, rot=(0, 360 / blades * i, 0), about=at, last=first + 1)
    return p


def de_bomber():
    m = Machine('de_bomber', PALETTE, 12, tumbles=('body',))
    # fuselage: a blunt steel nose, an open bomb bay, a tail
    ring = lambda y, w, lo, hi: [(a * w, y, lo + (hi - lo) * b) for a, b in ((1, .30), (1, .66), (.72, .94), (.34, 1), (-.34, 1), (-.72, .94), (-1, .66), (-1, .30), (-.62, .04), (-.25, 0), (.25, 0), (.62, .04))]
    m.loft('iron', [ring(.42, .42, .02, .86), ring(1.05, .41, .05, .84)], bevel=.012); m.loft('steel', [ring(1.07, .425, .04, .855), ring(1.30, .35, .12, .75), ring(1.46, .20, .24, .60)], bevel=.012); m.loft('iron', [ring(-1.46, .13, .44, .76), ring(-1.05, .26, .26, .82), ring(-.54, .41, .06, .86)], bevel=.012)
    m.prism('dark', [(-.56, .04), (.44, .04), (.44, .50), (-.56, .50)], .40); m.box('iron', (.05, .96, .30), (.395, -.06, .68), mirror=True, bevel=.010); m.box('steel', (.11, .98, .05), (.385, -.06, .845), mirror=True, bevel=.012)
    first = m.count(); m.lathe('rust', [(.02, -.31), (.09, -.30), (.140, -.20), (.150, .02), (.13, .16)], (.172, -.29, .68), axis='y', sides=12, smooth=50, mirror=True); m.lathe('bare', [(.135, .14), (.115, .22), (.05, .30), (0, .31)], (.172, -.29, .68), axis='y', sides=12, smooth=50, mirror=True)
    m.box('bare', (.014, .14, .24), (.172, -.535, .68), mirror=True); m.box('bare', (.24, .14, .014), (.172, -.535, .68), mirror=True); turned(m, 'dark', [(.135, -.02), (.160, -.016), (.160, .016), (.135, .02)], sides=12, smooth=50, mirror=True, **Seat((.172, -.32, .68), (-90, 0, 0))())
    m.repeat(first, (0, .49, 0)); m.tube('bare', [(.40, -.06, .86), (.22, -.06, .93), (0, -.06, .95)], .034, sides=6, mirror=True)
    # nose: a stove front, two guns and a cab above it
    grille(m, wall(90, (0, 1.39, .50), 30), .30, .20, 4, 'iron', .045, .04, middle=True); m.cyl('gun', .032, .34, (.27, 1.24, .44), axis='y', sides=8, mirror=True)
    m.hull('iron', [(a, b, c) for w, b, c in ((.31, .46, .82), (.29, 1.04, .80), (.25, .48, 1.03), (.20, .90, 1.01), (.23, 1.02, .85)) for a in (-w, w)], bevel=.014)
    m.box('hot', (.35, .014, .08), (0, .970, .925), rot=(36, 0, 0)); m.box('steel', (.46, .11, .022), (0, .930, 1.000), rot=(-12, 0, 0), bevel=.007); m.box('hot', (.014, .28, .07), (.272, .70, .93), rot=(0, -14, 0), mirror=True); m.box('team', (.34, .34, .022), (0, .66, 1.034), bevel=.007)
    # wings: thick riveted plates on a dark spar, the engines sit on the leading edge
    q = lambda x: (x - .40) / 1.38; lead, trail, top, low = (lambda x: .58 - .22 * q(x)), (lambda x: -.66 + .22 * q(x)), (lambda x: .70 - .05 * q(x)), (lambda x: .46 + .06 * q(x))
    def wing(material, x0, x1, y0=1., y1=0., grow=0., **k):
        """A slice of the wing between two widths; y0 and y1 are parts of the depth, 1 = leading edge."""
        at = lambda x, d: trail(x) + (lead(x) - trail(x)) * d; height = lambda x, d: (top(x) if .25 < d < .86 else (top(x) - .10 if d <= .001 else top(x) - .075 if d >= .999 else top(x) - .02)) + grow
        depths = sorted({y0, y1} | {d for d in (.25, .60, .86) if y1 < d < y0}); m.hull(material, [(x, at(x, d), z) for x in (x0, x1) for d in depths for z in (height(x, d), max(low(x) + (.06 if d < .01 or d > .99 else 0), height(x, d) - .20))], mirror=True, **k)
    wing('dark', .36, 1.74, .97, .03, -.022); wing('iron', .43, .60, .84, .22, bevel=.010); wing('team', .625, 1.335, .84, .22, bevel=.010); wing('iron', 1.36, 1.56, .84, .22, bevel=.010); wing('steel', .43, 1.56, 1., .87, bevel=.012); wing('rust', .43, .98, .19, 0, bevel=.008); wing('rust', 1.005, 1.56, .19, 0, bevel=.008); wing('steel', 1.585, 1.80, 1., 0., bevel=.014)
    m.bolts('metal', [(1.70, y, .664) for y in (.10, -.06, -.22)] + [(x, y, .705 - .05 * q(x)) for x in (.68, 1.28) for y in (-.02, -.30)], .020, mirror=True)
    # four engines
    for x, y in ((.80, .50), (1.36, .36)):
        if x < 1:
            first = m.count(); m.lathe('cast', [(.03, -.40), (.10, -.34), (.150, -.16), (.165, .10), (.160, .30), (.11, .36), (0, .36)], (x, y, .70), axis='y', sides=14, smooth=50, mirror=True); turned(m, 'steel', [(.150, -.05), (.190, -.045), (.190, .045), (.150, .05)], sides=14, smooth=50, mirror=True, **Seat((x, y + .27, .70), (-90, 0, 0))())
            for d in (-.06, .10): m.box('metal', (.095, .11, .12), (x + .080, y + d, .855), rot=(0, 26, 0), mirror=True, bevel=.014); m.box('metal', (.095, .11, .12), (x - .080, y + d, .855), rot=(0, -26, 0), mirror=True, bevel=.014)
            m.tube('brass', [(x + .15, y + .12, .78), (x + .21, y + .02, .77), (x + .21, y - .44, .745)], .034, sides=6, mirror=True); m.tube('brass', [(x - .15, y + .12, .78), (x - .21, y + .02, .77), (x - .21, y - .44, .745)], .034, sides=6, mirror=True); last = m.count()
        else: m.repeat(first, (x - .80, y - .50, -.02), last=last)
        propeller(m, (x, y + .42, .70 if x < 1 else .68), .35, 4., mirror=True)
        for s in (-1, 1): m.mark('exhaust', (s * x, y - .46, .78), aim=(0, -1, .1))
    # tail with two fins
    m.hull('iron', [(x, y, z) for x, y0, y1 in ((-.88, -1.42, -1.12), (.88, -1.42, -1.12), (0, -1.46, -.96)) for y in (y0, y1) for z in (.62, .70)], bevel=.012); m.box('steel', (1.52, .10, .040), (0, -1.45, .665), bevel=.008)
    m.hull('team', [(x, y, z) for x in (.70, .765) for y, z in ((-1.48, .56), (-1.00, .56), (-1.10, .88), (-1.32, 1.17), (-1.50, 1.17))], mirror=True, bevel=.010); m.hull('steel', [(x, y, z) for x in (.688, .777) for y, z in ((-1.00, .54), (-.93, .54), (-1.06, .92), (-1.29, 1.20), (-1.34, 1.18), (-1.12, .89))], mirror=True, bevel=.008)
    # gun blisters
    m.lathe('brass', [(.22, 0), (.22, .05), (.18, .06)], (0, -.77, .81), sides=14); m.lathe('cast', [(.19, .05), (.18, .12), (.13, .19), (.05, .215), (0, .215)], (0, -.77, .81), sides=14, smooth=60); m.cyl('gun', .028, .32, (.06, -.88, .93), axis='y', rot=(76, 0, 0), sides=7, mirror=True)
    m.lathe('cast', [(.13, 0), (.12, .06), (.07, .10), (0, .11)], (.36, -.72, .56), axis='x', sides=12, smooth=60, mirror=True); m.lathe('cast', [(0, 0), (.10, .02), (.16, .08), (.17, .12)], (0, -.70, 0), sides=12, smooth=60)
    m.mark('muzzle', (0, -.05, 0), aim=(0, 0, -1)); m.mark('smoke', (.8, -.1, .8)); m.mark('smoke', (-1.3, 0, .7)); m.mark('smoke', (0, -.9, .8)); return m


def de_airship():
    m = Machine('de_airship', PALETTE, 13, tumbles=('body',))
    # hull: bands of plates between iron ribs
    line = [(2.18, .16), (1.95, .34), (1.60, .54), (1.10, .72), (.45, .82), (-.30, .83), (-1.0, .75), (-1.60, .58), (-2.05, .38), (-2.32, .20)]; mid = 1.24
    def radius(y):
        for (y1, r1), (y0, r0) in zip(line, line[1:]):
            if y1 >= y >= y0: return r0 + (r1 - r0) * (y - y0) / (y1 - y0)
    def section(y, grow=0., n=18): r = radius(y) + grow; return [(r * math.cos(2 * math.pi * (i + .5) / n), y, mid + r * .84 * math.sin(2 * math.pi * (i + .5) / n)) for i in range(n)]
    stops = [2.18, 1.60, .92, .48, -.40, -.84, -1.60, -2.32]
    for a, b, material in zip(stops, stops[1:], ('bare', 'iron', 'team', 'iron', 'team', 'iron', 'bare')):
        ys = [a] + [y for y, _ in line if a - .05 > y > b + .05] + [b]; m.loft(material, [section(y) for y in ys], smooth=40)
    for y in stops[1:-1]: m.loft('iron', [section(y + .045, -.03), section(y + .040, .035), section(y - .040, .035), section(y - .045, -.03)], cap=False, smooth=25)
    # armoured deck along the spine
    deck = [(.10, 1.86), (.30, 1.45), (.40, .90), (.42, 0), (.40, -.80), (.28, -1.45), (.10, -1.80)]; plan = deck + [(-x, y) for x, y in deck[::-1]]
    m.plate('dark', [(x * .94, y) for x, y in plan], 1.70, 1.93); m.plate('steel', plan, 1.90, 1.965, bevel=.012); m.plate('deck', [(x * .84, y * .97) for x, y in plan], 1.96, 1.975)
    m.hull('iron', [(a, b, c) for w, b, c in ((.10, 1.95, 1.66), (.26, 1.30, 1.90), (.05, 2.02, 1.56), (.10, 1.90, 1.80), (.24, 1.30, 1.98)) for a in (-w, w)], bevel=.012)
    # bridge, furnace house, hatches
    m.hull('iron', [(a, b, c) for w, b, c in ((.27, .46, 1.96), (.24, .98, 1.96), (.27, .46, 2.14), (.23, .96, 2.14), (.20, .50, 2.27), (.17, .82, 2.27)) for a in (-w, w)], bevel=.014); m.box('hot', (.34, .014, .07), (0, .902, 2.195), rot=(46, 0, 0)); m.box('steel', (.44, .10, .024), (0, .845, 2.262), rot=(-10, 0, 0), bevel=.008); m.box('hot', (.014, .30, .06), (.235, .68, 2.19), rot=(0, -28, 0), mirror=True); m.box('team', (.28, .24, .022), (0, .62, 2.278), bevel=.007)
    m.box('iron', (.60, .74, .12), (0, -.18, 2.02), bevel=.014, taper=(.03, .03)); grille(m, Seat((0, -.18, 2.082)), .40, .50, 6, 'steel', .055, .045, middle=True)
    chimney(m, Seat((.20, -.74, 1.97), (10, 4, 0)), .095, .32, (.42,), mirror=True, sides=10)
    for s in (-1, 1): m.mark('exhaust', (s * .22, -.80, 2.30), aim=(0, -.6, 1))
    m.cyl('steel', .15, .06, (0, -1.10, 1.965), sides=12, bevel=.014); m.cyl('iron', .10, .05, (0, -1.10, 2.02), sides=10, bevel=.012); m.slats('metal', (.24, .30, .05), (0, -1.45, 1.99), 4, frame='dark'); m.slats('metal', (.22, .20, .05), (0, 1.22, 1.99), 3, frame='dark')
    m.tube('brass', [(.33, .40, 1.99), (.35, -.10, 1.99), (.33, -.60, 1.99), (.22, -.70, 2.0)], .030, sides=6, mirror=True)
    # prow: a spear head
    m.lathe('bare', [(.19, -.06), (.18, .05), (.12, .16), (.004, .40)], (0, 2.10, mid), axis='y', sides=10, smooth=50); turned(m, 'iron', [(.14, -.05), (.26, -.04), (.24, .05), (.14, .06)], sides=14, smooth=40, **Seat((0, 2.06, mid), (-90, 0, 0))())
    m.hull('bare', [(a, b, mid + c) for a, b, d in ((.08, 2.44, .012), (.30, 2.12, .02), (.70, 1.60, .03), (.62, 1.46, .035), (.30, 1.60, .05), (.05, 2.1, .05)) for c in (-d, d)], mirror=True, bevel=.010); m.hull('bare', [(a, b, mid + c) for b, c, d in ((2.44, .06, .012), (2.18, .27, .02), (1.94, .50, .03), (1.86, .46, .035), (2.0, .16, .04)) for a in (-d, d)], bevel=.010)
    # guns at the sides, each on its own turret
    first = m.count(); x, y, z = .90, .12, 1.80; m.hull('iron', [(.58, y - .36, z - .22), (.58, y + .36, z - .22), (.76, y - .16, 1.20), (.76, y + .16, 1.20)] + [(a, b, c) for a, b in ((.52, y - .36), (.52, y + .36), (1.02, y - .26), (1.02, y + .26), (1.14, y - .10), (1.14, y + .10)) for c in (z - .12, z - .02)], sym=False, bevel=.014); t = m.part('turret', 'turret', (x, y, z))
    base = m.count(); m.cyl('dark', .20, .04, (x, y, z - .03), sides=14, part=t); m.lathe('cast', [(.195, 0), (.225, .05), (.220, .20), (.16, .31), (.07, .345), (0, .345)], (x, y, z), sides=16, smooth=60, part=t); turned(m, 'steel', [(.21, .035), (.25, .042), (.25, .10), (.21, .11)], (x, y, z), sides=16, smooth=30, part=t); m.cyl('brass', .065, .04, (x, y - .02, z + .335), sides=8, bevel=.010, part=t)
    turned(m, 'team', [(.232, .20), (.172, .318), (.15, .29), (.21, .19)], (x, y, z), start=150, span=240, sides=8, part=t, bevel=.006); g = m.part('gun', 'gun', (x, y + .14, z + .24), t, (1, 0, 0), .08); gun = m.count()
    m.lathe('gun', [(.105, 0), (.105, .09), (.074, .12), (.070, .20), (.094, .23), (.098, .33), (.068, .33), (.050, .27), (0, .27)], (x, y + .13, z + .24), axis='y', sides=11, part=g, smooth=40); turned(m, 'brass', [(.065, -.02), (.090, -.016), (.090, .016), (.065, .02)], sides=11, part=g, smooth=40, **Seat((x, y + .29, z + .24), (-90, 0, 0))()); last = m.count()
    t2 = m.part('turret', 'turret', (-x, y, z)); m.repeat(first, rot=(0, 0, 180), about=(0, y, 0), last=base); m.repeat(base, (-2 * x, 0, 0), t2, last=gun); g2 = m.part('gun', 'gun', (-x, y + .14, z + .24), t2, (1, 0, 0), .08); m.repeat(gun, (-2 * x, 0, 0), g2, last=last)
    m.mark('muzzle', (x, y + .47, z + .24), g); m.mark('muzzle', (-x, y + .47, z + .24), g2)
    # engines with pusher propellers
    m.hull('iron', [(a, b, c) for a, b in ((.50, -1.05), (.50, -1.45), (.92, -1.10), (.92, -1.40)) for c in (1.10, 1.16)], mirror=True, bevel=.010); m.lathe('cast', [(0, -.34), (.07, -.33), (.13, -.22), (.14, .16), (.09, .26), (0, .28)], (.94, -1.24, 1.13), axis='y', sides=12, smooth=50, mirror=True); m.box('metal', (.10, .22, .06), (.94, -1.20, 1.28), mirror=True, bevel=.010)
    turned(m, 'brass', [(.125, -.02), (.155, -.016), (.155, .016), (.125, .02)], sides=12, smooth=50, mirror=True, **Seat((.94, -1.12, 1.13), (-90, 0, 0))()); propeller(m, (.94, -1.62, 1.13), .31, 3., mirror=True)
    # tail
    m.hull('team', [(a, b, c) for c in (mid - .025, mid + .025) for a, b in ((.34, -1.80), (.98, -2.10), (1.02, -2.46), (.30, -2.36))], mirror=True, bevel=.010); m.hull('team', [(a, b, c) for a in (-.028, .028) for b, c in ((-1.72, 1.60), (-2.06, 2.14), (-2.44, 2.16), (-2.34, 1.40))], bevel=.010); m.box('bare', (.70, .05, .07), (.66, -2.42, mid), rot=(0, 0, -8), mirror=True, bevel=.010); m.box('bare', (.07, .05, .74), (0, -2.42, 1.80), rot=(-4, 0, 0), bevel=.010)
    m.hull('iron', [(a, b, c) for a in (-.03, .03) for b, c in ((-1.72, .90), (-2.00, .56), (-2.36, .58), (-2.34, 1.05))], bevel=.010)
    # gondola
    m.hull('iron', [(a, b, c) for w, b, c in ((.24, -.90, .62), (.30, .90, .62), (.18, -.80, .05), (.24, .66, .05), (.24, .92, .30)) for a in (-w, w)], bevel=.016); grille(m, wall(90, (0, .885, .36), 12), .30, .18, 4, 'steel', .04, .04, middle=True); m.box('hot', (.014, .90, .07), (.268, 0, .42), rot=(0, 6, 0), mirror=True); m.box('dark', (.20, .80, .05), (0, -.1, .025))
    m.mark('smoke', (.3, .8, 2.0)); m.mark('smoke', (-.4, -.4, 1.9)); m.mark('smoke', (0, -1.6, 1.8)); return m


def bastion(r, inner, c, cut):
    """A square of half width `inner` with a bastion of half width `r` on every corner; c = half length of the sides between them."""
    d = r - inner; quarter = [(inner, c), (r, c + d), (r, r - cut), (r - cut, r), (c + d, r), (c, inner)]; out = []
    for i in range(4):
        out += quarter; quarter = [(-y, x) for x, y in quarter]
    return out


def brazier(m, at, r=.17, h=.44, **k):
    """An iron bowl of embers on a foot."""
    m.lathe('cast', [(r * .80, 0), (r * .70, h * .10), (r * .32, h * .22), (r * .32, h * .45), (r, h * .74), (r * 1.10, h), (r * .88, h), (r * .70, h * .82), (0, h * .82)], at, sides=10, smooth=50, **k); m.cyl('glow', r * .80, .03, V(at) + V((0, 0, h * .84)), r2=r * .3, sides=8, **k)


def gate(m, x, y, z0, z1, bars=3):
    """A jaw of bars with points on top; it sinks into the floor when something comes out."""
    h = z1 - z0; d = m.part('gate', 'door', (0, y, (z0 + z1) / 2), axis=(0, 0, 1), value=-h - .02); pitch = x / (bars + .5)
    for i in range(bars + 1): side = dict(mirror=True) if i else {}; m.box('gun', (.065, .065, h - .15), (i * pitch, y, z0 + (h - .15) / 2), part=d, **side); spike(m, (i * pitch, y, z1 - .16), .16, .050, sides=4, part=d, **side)
    for q in (.10, .42, .74): m.box('gun', (2 * x, .085, .07), (0, y + .005, z0 + h * q), part=d, bevel=.01)


def de_hq():
    m = Machine('de_hq', LARGE, 5)
    # foundation: cobbles in the shape of a star fort, iron plates on the corners
    star = bastion(2.78, 2.50, 1.40, .34); slab(m, 'cobble', star, .16, hole=within(star, .70), bevel=.025)
    corner = [(1.72, 1.72), (2.62, 1.78), (2.62, 2.40), (2.40, 2.62), (1.78, 2.62)]; block(m, 'deck', corner, corner, .15, .20, mirror=True, bevel=.012); block(m, 'deck', [(x, -y) for x, y in corner[::-1]], [(x, -y) for x, y in corner[::-1]], .15, .20, mirror=True, bevel=.012)
    # first storey: dark core, riveted plates that lean on it
    block(m, 'dark', square(1.96), square(1.70), .16, 1.12, ())
    for facing, sides in ((0, dict(mirror=True)), (-90, {})):
        f = along(facing)
        for a, b in ((-1.62, -.56), (-.52, .52), (.56, 1.62)):
            if not sides and a < -.6: continue
            slope(m, 'rust' if abs(a + b) < .1 else 'iron', f, (a, b, 1.95, .16), (a * .94, b * .94, 1.73, 1.02), .10, bevel=.022, **(sides or (dict(mirror=True) if a > 0 else {})))
        slope(m, 'iron', f, (-1.72, 1.72, 1.98, .15), (-1.70, 1.70, 1.96, .30), .16, bevel=.02, **sides)
    f = along(90); slope(m, 'team', f, (-1.62, -.98, 1.95, .16), (-1.52, -.98, 1.73, 1.02), .10, mirror=True, bevel=.022); slope(m, 'iron', f, (-1.72, -.98, 1.98, .15), (-1.70, -.98, 1.96, .30), .16, mirror=True, bevel=.02)
    for y in (-1.08, 1.08): grille(m, wall(0, (1.985, y, .66), 14), .50, .34, 5, 'steel', .07, .05, bevel=.014, mirror=True)
    # buttresses on the corners with spikes
    for sy in (1, -1):
        f = along(45 * sy); m.hull('steel', [f(u, o, z) for u in (-.18, .18) for o, z in ((2.3, .16), (3.18, .16), (3.04, .50), (2.64, 1.36), (2.2, 1.36))], mirror=True, bevel=.03); m.hull('dark', [f(u, o, z) for u in (-.26, .26) for o, z in ((2.2, .16), (2.92, .16), (2.80, .42), (2.42, 1.20), (2.1, 1.20))], mirror=True)
        spike(m, f(0, 2.42, 1.34), .66, .115, sides=8, mirror=True); m.bolts('metal', [f(0, 2.98 - .1 * i, .62 + .23 * i) for i in range(3)], .040, up=f(0, .87, .45), mirror=True)
    # terrace with a parapet
    slab(m, 'iron', square(1.98, .30), 1.24, 1.08, .960, hole=square(1.70, .26), bevel=.03); block(m, 'deck', square(1.78, .28), square(1.78, .28), 1.23, 1.255, square(1.24, .26))
    for y in (-1.20, -.60, 0, .60, 1.20): spike(m, (1.875, y, 1.22), .30, .070, sides=4, mirror=True)
    spike(m, (1.34, 1.875, 1.22), .30, .070, sides=4, mirror=True); enamel(m, Seat((1.58, 0, 1.255)), .38, 2.40, .05, .030, .024, mirror=True)
    for y in (-.36, .36): m.box('iron', (.43, .07, .075), (1.58, y, 1.275), mirror=True, bevel=.014)
    # second storey
    block(m, 'dark', square(1.32, .30), square(1.16, .28), 1.25, 1.88, ())
    for facing, sides in ((0, dict(mirror=True)), (90, {})):
        f = along(facing); slope(m, 'iron', f, (-.98, .98, 1.31, 1.25), (-.86, .86, 1.16, 1.84), .09, bevel=.022, **sides)
        grille(m, wall(facing, f(0, 1.345, 1.56), 14), .90, .20, 9, 'steel', .055, .05, bevel=.014, middle=not sides, **sides)
    for sy in (1, -1): f = along(45 * sy); slope(m, 'steel', f, (-.19, .19, 1.62, 1.25), (-.17, .17, 1.42, 1.90), .11, bevel=.022, mirror=True)
    slab(m, 'iron', square(1.30, .34), 1.96, 1.84, .962, hole=square(.95, .34), bevel=.025)
    # the great gear turns around the tower above a ring of embers and drives two pinions
    turned(m, 'dark', [(1.08, 1.94), (1.16, 1.94), (1.16, 2.02), (1.08, 2.02)], sides=24); turned(m, 'lava', [(.72, 2.0), (1.13, 2.0), (1.13, 2.035), (.72, 2.035)], sides=24, sym=False); teeth, small, r, tooth = 30, 8, 1.46, .125; pitch = r - tooth / 2; far = pitch * (1 + small / teeth); place = far * math.sqrt(.5)
    t = m.part('gear', 'spin', (0, 0, 2.06), value=.02); gear(m, 'steel', Seat((0, 0, 2.10)), r, .15, teeth, tooth, .17, part=t); turned(m, 'iron', [(.72, -.05), (.86, -.05), (.86, .08), (.72, .08)], (0, 0, 2.10), sides=24, part=t, bevel=.012)
    first = m.count(); m.box('steel', (.40, .16, .10), (1.0, 0, 2.10), part=t, sym=False, bevel=.014, taper=(0, .02)); m.cyl('brass', .060, .05, (1.245, 0, 2.165), sides=8, part=t, sym=False, bevel=.014); around(m, first, 10)
    first = m.count(); start = 225 - .25 * 360 / small
    p = m.part('pinion', 'spin', (place, place, 2.06), value=-.02 * teeth / small); gear(m, 'metal', Seat((place, place, 2.10)), pitch * small / teeth + tooth / 2, .19, small, tooth, .10, start, part=p); m.cyl('brass', .17, .25, (place, place, 2.00), sides=12, bevel=.02, part=p, sym=False); m.cyl('dark', .24, .10, (place, place, 2.05), sides=12, part=p, sym=False)
    last = m.count(); p2 = m.part('pinion', 'spin', (-place, place, 2.06), value=-.02 * teeth / small); m.repeat(first, (-2 * place, 0, 0), p2, (0, 0, 315 - .75 * 360 / small - start), (place, place, 0), last)
    m.cyl('iron', .22, .80, (place, place, 1.20), sides=10, mirror=True)
    # tower: an iron head with leaning windows under a roof in team colour
    block(m, 'iron', square(.72, .16), square(.58, .12), 2.0, 2.34, (), bevel=.02); m.plate('iron', square(.76, .20), 2.32, 2.46, .04, bevel=.025); block(m, 'dark', square(.66, .16), square(.42, .10), 2.46, 2.90)
    for facing, sides in ((0, dict(mirror=True)), (90, {})):
        f = along(facing); w = wall(facing, f(0, .575, 2.64), 28); m.box('hot', (.86, .17, .012), **w((0, 0, .012)), **sides)
        for u in (.36, .18, 0, -.18, -.36):
            if sides or u >= 0: m.box('iron', (.05, .24, .06), **w((u, .01, .03)), **(sides or (dict(mirror=True) if u else {})))
        m.box('steel', (.98, .06, .11), **w((0, -.115, .04)), bevel=.016, **sides)
    m.plate('iron', square(.62, .17), 2.80, 2.93, .05, bevel=.025); block(m, 'dark', square(.54, .15), square(.34, .08), 2.92, 3.10)
    for facing, sides in ((0, dict(mirror=True)), (-90, {}), (90, {})): slope(m, 'team', along(facing), (-.43, .43, .545, 2.92), (-.25, .25, .335, 3.10), .035, bevel=.012, **sides)
    m.lathe('cast', [(.30, 0), (.30, .06), (.24, .10), (.22, .20), (.28, .28), (.28, .34), (.22, .34), (.18, .24), (0, .24)], (0, 0, 3.09), sides=14, smooth=50); m.cyl('glow', .185, .03, (0, 0, 3.33), r2=.09, sides=12)
    for sy in (1, -1): spike(m, (.62, .62 * sy, 2.42), .62, .085, sides=8, mirror=True)
    # gatehouse: a furnace mouth under two slits
    front = [(1.5, .16), (2.46, .16), (2.36, 1.04), (1.98, 1.64), (1.5, 1.64)]; m.hull('iron', [(x, y, z) for x in (.46, .96) for y, z in front], mirror=True, bevel=.03); m.hull('iron', [(x, y, z) for x in (-.55, .55) for y, z in ((1.5, 1.02), (2.345, 1.02), (1.98, 1.64), (1.5, 1.64))], bevel=.02)
    m.box('glow', (.96, .02, .90), (0, 2.13, .60)); m.box('dark', (1.0, .5, .03), (0, 2.26, .17))
    m.hull('steel', [(x, y, z) for z, x0, x1 in ((.16, .45, .65), (1.03, .39, .59)) for x in (x0, x1) for y in (2.36 - (z - .16) * .11, 2.55 - (z - .16) * .11)], mirror=True, bevel=.024); m.hull('steel', [(x, y, z) for x in (-.66, .66) for y, z in ((2.28, .99), (2.47, .99), (2.45, 1.17), (2.27, 1.17))], bevel=.024)
    m.bolts('metal', [(.54 - z * .06, 2.565 - z * .11, z) for z in (.32, .60, .88)] + [(x, 2.46, 1.08) for x in (.18, .5)], .034, up=(0, 1, .1), mirror=True)
    e = wall(90, (0, 2.17, 1.34), 32.3); eye = lambda low, high: [e.point((x, y, z)) for x, y in ((.13, -.09), (.52, .02), (.50, .15), (.13, .015)) for z in (low, high)]
    m.hull('dark', [e.point((x, y, z)) for x, y in ((.09, -.13), (.57, -.01), (.55, .19), (.09, .05)) for z in (0, .02)], mirror=True); m.hull('hot', eye(.02, .032), mirror=True)
    m.hull('steel', [e.point((x, y, z)) for x, y in ((.06, .02), (.66, .16), (.66, .27), (.06, .17)) for z in (0, .13)], mirror=True, bevel=.022); m.hull('steel', [e.point(p) for p in ((-.07, -.14, 0), (.07, -.14, 0), (-.05, .24, 0), (.05, .24, 0), (-.05, -.12, .12), (.05, -.12, .12), (-.035, .20, .15), (.035, .20, .15))], bevel=.018)
    m.plate('iron', [(1.02, 1.36), (1.02, 2.04), (-1.02, 2.04), (-1.02, 1.36)], 1.62, 1.76, .04, bevel=.03); enamel(m, Seat((0, 1.70, 1.76)), 1.86, .54, .05, .03, .024)
    spike(m, (.88, 2.00, 1.72), .46, .09, sides=8, mirror=True); spike(m, (.80, 2.30, 1.20), .40, .08, (-55, 0, 0), sides=8, mirror=True)
    gate(m, .47, 2.27, .17, 1.00)
    m.hull('deck', [(x, y, z) for x in (-.62, .62) for y, z in ((2.40, .16), (2.40, .19), (2.78, .02), (2.78, 0))]); m.hull('steel', [(x, y, z) for x in (.60, .76) for y, z in ((2.46, .16), (2.46, .36), (2.76, .18), (2.76, 0))], mirror=True, bevel=.02)
    brazier(m, (1.36, 2.26, .16), .19, .56, mirror=True)
    # chimneys, pipes, chains
    for x, y, r, h in ((1.42, -1.42, .27, 2.26), (.62, -1.62, .19, 1.76)): chimney(m, Seat((x, y, 1.24)), r, h, (.28, .52, .72), mirror=True)
    m.tube('brass', [(1.42, -1.42, 1.40), (1.98, -1.42, 1.40), (2.14, -1.42, 1.28), (2.28, -1.42, .62), (2.30, -1.42, .15)], .075, sides=8, mirror=True); m.cyl('brass', .12, .05, (2.30, -1.42, .20), sides=10, mirror=True)
    chain(m, (.88, 2.02, 1.86), (1.72, 1.74, 1.62), .20, .13, mirror=True)
    m.mark('exit', (0, 3.4, 0)); m.mark('smoke', (1.2, 1.3, 1.4)); m.mark('smoke', (-1.3, -.4, 1.4)); m.mark('smoke', (0, .3, 2.9)); m.mark('lamp', (0, 2.9, .6))
    for s in (-1, 1): m.mark('chimney', (s * 1.42, -1.42, 3.50), aim=(0, 0, 1)); m.mark('chimney', (s * .62, -1.62, 3.0), aim=(0, 0, 1))
    return m


def cog(r, teeth, tooth):
    """Outline of a foundation in the shape of a cog wheel."""
    pitch = 2 * math.pi / teeth; return [(q * math.cos((i + d) * pitch), q * math.sin((i + d) * pitch)) for i in range(teeth) for q, d in ((r - tooth, -.36), (r, -.24), (r, .24), (r - tooth, .36))]


def slab(m, material, outline, z1, z0=0., inset=.985, **k):
    """A foundation: low, with a leaning edge, open below."""
    k.setdefault('bevel', .02); block(m, material, outline, [(x * inset, y * inset) for x, y in outline], z0, z1, **k)


def rect(x0, y0, x1, y1): return [(x1, y0), (x1, y1), (x0, y1), (x0, y0)]


def insulator(m, at, h, r=.10, discs=4, **k):
    """A post of pale discs with a spark ball."""
    profile = [(r * .6, 0)]
    for i in range(discs): z = h * (.06 + .74 * i / discs); profile += [(r * .5, z), (r, z + h * .04), (r * .9, z + h * .09), (r * .5, z + h * .13)]
    m.lathe('steel', profile + [(r * .4, h * .82), (0, h * .82)], at, sides=10, smooth=30, **k); m.lathe('hot', [(0, h * .80), (r * .62, h * .85), (r * .75, h * .91), (r * .5, h * .97), (0, h)], at, sides=8, smooth=60, **k)


def panel(m, material, outline, y0, y1, **k):
    """A plate that stands across the view: outline in (x, z), drawn from y0 to y1."""
    n = len(outline); m.mesh(material, [(x, y0, z) for x, z in outline] + [(x, y1, z) for x, z in outline], [list(range(n)), list(range(2 * n - 1, n - 1, -1))] + [[i, i + n, (i + 1) % n + n, (i + 1) % n] for i in range(n)], **k)


def de_power():
    m = Machine('de_power', LARGE, 14)
    slab(m, 'cobble', bastion(1.70, 1.54, .80, .22), .15); slab(m, 'deck', square(1.42, .22), .20, .14, 1., bevel=.012)
    # two boilers with furnace doors
    x, z, r, first = -1.0, .90, .42, m.count(); k = dict(sym=False); m.box('cobble', (.74, 1.62, .36), (x, -.13, .36), bevel=.025, **k); round_y = lambda y: Seat((x, y, z), (-90, 0, 0))
    m.lathe('cast', [(0, -.94), (.18, -.93), (.33, -.85), (r, -.68), (r, .74), (.37, .78), (0, .78)], (x, 0, z), axis='y', sides=20, smooth=50, **k)
    for y in (-.64, -.16, .32, .72): turned(m, 'steel', [(r - .03, -.045), (r + .04, -.035), (r + .04, .035), (r - .03, .045)], sides=20, smooth=40, **round_y(y)(), **k)
    for y in (-.40, .08): turned(m, 'team', [(r - .01, -.185), (r + .032, -.175), (r + .032, .175), (r - .01, .185)], start=-152, span=124, sides=8, bevel=.010, **round_y(y)(), **k)
    for a in (-60, 0, 60): m.bolts('metal', [(x + (r + .04) * math.sin(math.radians(a)), y, z + (r + .04) * math.cos(math.radians(a))) for y in (-.16, .32)], .026, up=(math.sin(math.radians(a)), 0, math.cos(math.radians(a))), **k)
    grille(m, wall(90, (x, .785, .84), 0), .42, .30, 5, 'steel', .065, .06, bevel=.014, **k); m.cyl('brass', .085, .05, (x, .78, 1.19), axis='y', sides=10, bevel=.012, **k); m.cyl('hot', .055, .012, (x, .825, 1.19), axis='y', sides=8, **k)
    m.lathe('brass', [(.09, 0), (.09, .07), (.13, .08), (.13, .12), (.07, .17), (0, .17)], (x, .53, z + r - .02), sides=10, **k)
    m.box('iron', (.66, .56, .86), (x, -1.18, .57), bevel=.03, taper=(.05, .05), **k); chimney(m, Seat((x, -1.18, .98)), .25, 2.10, (.22, .47, .70), sides=14, **k); m.box('hot', (.012, .34, .10), (x - .345, .30, .42), **k); last = m.count(); m.repeat(first, (.98, 0, 0), last=last)
    for q in (x, x + .98): m.mark('chimney', (q, -1.18, 3.08), aim=(0, 0, 1))
    m.tube('brass', [(x, -.40, 1.34), (x, -.40, 1.46), (x + .10, -.40, 1.54), (x + .88, -.40, 1.54), (x + .98, -.40, 1.46), (x + .98, -.40, 1.34)], .055, sides=8, sym=False)
    # coal in front of the doors
    heap(m, 'coal', (-1.02, 1.20, .19), .38, .46, 16); heap(m, 'coal', (-.06, 1.22, .19), .34, .36, 14)
    for q in (-1.46, -.54, .38): m.box('rust', (.06, .74, .30), (q, 1.20, .34), bevel=.012, sym=False); m.box('steel', (.09, .10, .36), (q, 1.55, .37), bevel=.014, sym=False)
    # engine with the flywheel
    ex, ey, ez = .98, .91, .94; m.box('iron', (.88, 1.62, .34), (ex, -.16, .36), bevel=.03, sym=False); m.box('rust', (.62, .98, .62), (ex, -.02, .80), bevel=.025, taper=(.06, .05), sym=False); m.box('team', (.60, .96, .07), (ex, -.02, 1.13), bevel=.018, sym=False)
    for y, v in ((-.26, .17), (.20, -.17)):
        m.cyl('cast', .20, .46, (ex, y, 1.15), sides=14, bevel=.025, sym=False); turned(m, 'brass', [(.19, -.03), (.225, -.024), (.225, .024), (.19, .03)], (ex, y, 1.50), sides=14, smooth=50); base = 1.60 if v > 0 else 1.77
        q = m.part('piston', 'pump', (ex, y, base), axis=(0, 0, 1), value=v); m.cyl('bare', .060, .36, (ex, y, base - .22), sides=8, part=q, sym=False); m.cyl('brass', .13, .09, (ex, y, base + .13), sides=10, bevel=.018, part=q, sym=False)
    w = m.part('flywheel', 'spin', (ex, ey, ez), axis=(0, 1, 0), value=.45); s = Seat((ex, ey, ez), (-90, 0, 0)); turned(m, 'steel', [(.52, -.08), (.68, -.07), (.68, .07), (.52, .08)], sides=26, smooth=40, part=w, bevel=.014, **s()); m.cyl('brass', .14, .26, sides=12, bevel=.02, part=w, **s((0, 0, -.10))); m.cyl('metal', .075, .40, sides=10, part=w, **s((0, 0, -.48)))
    first = m.count(); m.box('rust', (.10, .08, .44), (ex, ey, ez + .33), part=w, bevel=.014, sym=False)
    for i in range(1, 6): m.repeat(first, rot=(0, 60 * i, 0), about=(ex, ey, ez), last=first + 1)
    turned(m, 'team', [(.54, .06), (.66, .06), (.66, .105), (.54, .105)], start=20, span=70, sides=5, part=w, bevel=.010, **s())
    # power goes out over pale insulators
    m.box('iron', (.92, .44, .46), (ex, -1.22, .42), bevel=.03, sym=False); m.box('steel', (.94, .46, .05), (ex, -1.22, .66), bevel=.012, sym=False); first = m.count(); insulator(m, (ex - .30, -1.22, .68), .92, .115, 5, sym=False); last = m.count()
    for i in (1, 2): m.repeat(first, (.30 * i, 0, 0), last=last)
    for px in (1.52, -1.52): spike(m, (px, 1.52, .14), .42, .075, sides=8, sym=False)
    m.mark('smoke', (-.5, -.2, 1.4)); m.mark('smoke', (1.0, -.1, 1.7)); m.mark('lamp', (-.5, 1.2, .8)); return m


def de_barracks():
    m = Machine('de_barracks', LARGE, 15)
    star = bastion(1.90, 1.74, .94, .24); slab(m, 'cobble', star, .15)
    # leaning riveted walls
    block(m, 'dark', rect(-1.56, -1.56, 1.56, 1.26), rect(-1.40, -1.40, 1.40, 1.10), .15, 1.02); f = along(0)
    for a, b, material in ((-1.50, -.62, 'iron'), (-.58, .30, 'rust'), (.34, 1.22, 'iron')): slope(m, material, f, (a, b, 1.55, .15), (a * .95, b * .95, 1.41, .96), .09, mirror=True, bevel=.022)
    for y in (-.60, .32): m.hull('steel', [(x, y + a, z) for a in (-.07, .07) for x, z in ((1.40, .15), (1.86, .15), (1.80, .34), (1.60, 1.10), (1.40, 1.10))], mirror=True, bevel=.022); spike(m, (1.51, y, 1.08), .34, .070, sides=6, mirror=True)
    f = along(-90); slope(m, 'iron', f, (.06, 1.46, 1.55, .15), (.06, 1.36, 1.41, .96), .09, mirror=True, bevel=.022); f = along(90); slope(m, 'iron', f, (-1.46, -.78, 1.25, .15), (-1.36, -.78, 1.11, .96), .09, mirror=True, bevel=.022)
    slab(m, 'iron', rect(-1.55, -1.55, 1.55, 1.25), 1.13, .98, .960, bevel=.03); block(m, 'deck', rect(-1.38, -1.38, 1.38, 1.08), rect(-1.38, -1.38, 1.38, 1.08), 1.12, 1.145)
    # two halls under iron vaults
    x, z = .82, 1.14; arc = lambda y, w, h: [(x + w * math.cos(math.pi * i / 9), y, z + h * math.sin(math.pi * i / 9)) for i in range(10)]
    for y0, y1, material in ((-1.32, -.62, 'iron'), (-.56, .10, 'rust'), (.16, .86, 'team')): m.loft(material, [arc(y0, .54, .52), arc(y1, .54, .52)], mirror=True, bevel=.010)
    for y in (-1.36, -.59, .13, .90): m.loft('steel', [arc(y - .055, .57, .555), arc(y - .045, .60, .585), arc(y + .045, .60, .585), arc(y + .055, .57, .555)], mirror=True)
    for y in (-.59, .13): m.bolts('metal', [(x + .60 * math.cos(a), y, z + .585 * math.sin(a)) for a in (.6, 1.57, 2.54)], .028, mirror=True)
    grille(m, wall(90, (x, .965, 1.32), 0), .48, .20, 5, 'iron', .05, .05, bevel=.012, mirror=True); m.box('iron', (.32, .42, .14), (x, -.23, z + .54), mirror=True, bevel=.02); m.box('glow', (.20, .30, .02), (x, -.23, z + .612), mirror=True)
    for y in (-.33, -.23, -.13): m.box('dark', (.21, .035, .03), (x, y, z + .625), mirror=True)
    chimney(m, Seat((0, -1.16, 1.13)), .17, 1.17, (.35, .66)); m.mark('chimney', (0, -1.16, 2.30), aim=(0, 0, 1)); m.slats('metal', (.34, .42, .05), (0, -.55, 1.175), 5, frame='dark'); m.tube('brass', [(.13, -.90, 1.20), (.13, .30, 1.20), (.13, .50, 1.20)], .045, sides=7, mirror=True); m.box('dark', (.30, .30, .08), (0, .20, 1.17), bevel=.016)
    # gatehouse with fangs over the gate
    front = [(1.0, .15), (1.84, .15), (1.75, 1.0), (1.46, 1.52), (1.0, 1.52)]; m.hull('iron', [(q, y, h) for q in (.42, .82) for y, h in front], mirror=True, bevel=.03); m.hull('iron', [(q, y, h) for q in (-.5, .5) for y, h in ((1.0, .94), (1.75, .94), (1.46, 1.52), (1.0, 1.52))], bevel=.02)
    m.box('glow', (.88, .02, .82), (0, 1.52, .55)); m.box('dark', (.90, .4, .03), (0, 1.66, .165)); gate(m, .43, 1.66, .16, .95, 2)
    for px, side in ((0, {}), (.22, dict(mirror=True)), (.44, dict(mirror=True))): spike(m, (px, 1.76, 1.02), .32, .085, (146, 0, 0), sides=4, **side)
    m.hull('steel', [(q, y, h) for q in (-.64, .64) for y, h in ((1.70, .96), (1.86, .98), (1.70, 1.14), (1.80, 1.14))], bevel=.022); m.hull('steel', [(q, y, h) for h, x0, x1 in ((.15, .42, .60), (.98, .42, .60)) for q in (x0, x1) for y in (1.80 - (h - .15) * .1, 1.92 - (h - .15) * .1)], mirror=True, bevel=.022)
    m.bolts('metal', [(.51, 1.925 - (h - .15) * .1, h) for h in (.30, .56, .82)], .030, up=(0, 1, .1), mirror=True); m.plate('iron', rect(-.88, .92, .88, 1.54), 1.50, 1.63, .04, bevel=.028); enamel(m, Seat((0, 1.22, 1.63)), 1.30, .40, .045, .03, .024); spike(m, (.76, 1.44, 1.60), .42, .085, sides=8, mirror=True)
    e = wall(90, (0, 1.61, 1.27), 29); m.hull('hot', [e.point((a, b, c)) for a, b in ((.12, -.05), (.42, .02), (.42, .10), (.12, .03)) for c in (.0, .02)], mirror=True); m.hull('steel', [e.point((a, b, c)) for a, b in ((.06, .035), (.54, .135), (.54, .22), (.06, .15)) for c in (0, .11)], mirror=True, bevel=.018)
    # round towers with chains to the gate
    o = (1.46, 1.36, 0); m.lathe('cast', [(.36, .15), (.32, .30), (.27, .90), (.27, 1.22), (.34, 1.30), (.34, 1.42), (.24, 1.42), (0, 1.42)], o, sides=12, smooth=40, mirror=True); m.lathe('steel', [(.38, 1.40), (.36, 1.46), (.17, 1.70), (.06, 1.80), (.010, 2.28)], o, sides=12, smooth=35, mirror=True); first = m.count(); m.tube('iron', [(1.46 + .365, 1.36, 1.485), (1.46 + .18, 1.36, 1.71), (1.46 + .05, 1.36, 1.86)], .022, sides=4, mirror=True, smooth=10)
    for i in range(1, 6): m.repeat(first, rot=(0, 0, 60 * i), about=(1.46, 1.36, 0), last=first + 1)
    m.box('hot', (.16, .02, .07), (1.46, 1.635, 1.10), mirror=True); m.box('hot', (.02, .16, .07), (1.735, 1.36, 1.10), mirror=True)
    turned(m, 'brass', [(.26, .82), (.31, .83), (.31, .89), (.26, .90)], o, sides=12, smooth=50, mirror=True); chain(m, (.84, 1.46, 1.52), (1.22, 1.44, 1.36), .10, .12, mirror=True); brazier(m, (1.02, 1.66, .15), .16, .48, mirror=True)
    m.hull('deck', [(q, y, h) for q in (-.50, .50) for y, h in ((1.80, .15), (1.80, .18), (1.94, .02), (1.94, 0))])
    m.mark('exit', (0, 2.6, 0)); m.mark('smoke', (.8, -.3, 1.7)); m.mark('smoke', (-.8, .4, 1.6)); m.mark('smoke', (0, 1.1, 1.6)); m.mark('lamp', (0, 2.0, .6)); return m


def de_factory():
    m = Machine('de_factory', LARGE, 16)
    slab(m, 'cobble', square(2.70, .36), .15, hole=within(square(2.70, .36), .80, .655, -.52)); slab(m, 'deck', rect(-1.55, 1.2, 1.55, 2.66), .18, .14, 1., bevel=.012); m.box('bare', (.07, 1.36, .06), (1.60, 1.94, .17), mirror=True, bevel=.014)
    # hall: dark core with a glowing hearth behind the gate
    top = 1.94; block(m, 'dark', rect(-2.18, -2.34, 2.18, .0), rect(-2.14, -2.30, 2.14, .0), .15, top, ()); block(m, 'dark', rect(1.42, .0, 2.18, 1.3), rect(1.42, .0, 2.14, 1.3), .15, top, (), mirror=True); m.box('dark', (2.90, 1.4, .10), (0, .68, top - .05))
    m.box('glow', (2.80, .02, 1.10), (0, .30, .70)); m.box('deck', (.40, 1.2, .03), (1.22, .90, .17), mirror=True); m.box('glow', (2.04, 1.06, .02), (0, .84, .165))
    for x in (0, .32, .64, .96, 1.28): m.box('iron', (.09, .08, 1.12), (x, .35, .70), **(dict(mirror=True) if x else {}))
    for i in range(7): m.box('dark', (2.06, .085, .05), (0, .40 + .155 * i, .185), bevel=.01)
    m.box('steel', (.09, 1.12, .06), (1.03, .86, .185), mirror=True, bevel=.014)
    f = along(0)
    for a, b, material in ((-2.30, -1.46, 'iron'), (-1.34, -.50, 'rust'), (-.38, .44, 'iron'), (.56, 1.20, 'rust')): slope(m, material, f, (a, b, 2.18, .15), (a, b, 2.12, 1.86), .09, mirror=True, bevel=.022)
    for y in (-2.36, -1.40, -.44, .50): m.hull('steel', [(x, y + a, z) for a in (-.075, .075) for x, z in ((2.10, .15), (2.64, .15), (2.58, .40), (2.30, 2.06), (2.10, 2.06))], mirror=True, bevel=.022); spike(m, (2.20, y, 2.04), .30, .07, sides=6, mirror=True)
    for y in (-.92, .02): grille(m, wall(0, (2.262, y, .95), 2), .46, .40, 4, 'steel', .06, .06, bevel=.014, mirror=True)
    slab(m, 'iron', rect(-2.30, -2.44, 2.30, 1.30), top + .08, top - .04, .976, hole=rect(-2.0, -1.5, 2.0, 1.0), bevel=.028); slope(m, 'iron', along(-90), (.06, 2.14, 2.34, .15), (.06, 2.10, 2.29, 1.86), .08, mirror=True, bevel=.022)
    # sawtooth roof: lights look to the front, plates lean back
    for i, y in enumerate((1.06, .16, -.74)):
        body(m, 'dark', [(y, top), (y, 2.50), (y - .86, 2.06), (y - .86, top)], 2.10); m.box('glow', (4.10, .02, .32), (0, y + .005, 2.26)); m.box('steel', (4.30, .10, .08), (0, y - .02, 2.525), bevel=.018); m.box('iron', (4.20, .05, .06), (0, y + .02, 2.075), bevel=.012)
        for x in (.17, .51, .85, 1.19, 1.53, 1.87): m.box('iron', (.055, .05, .36), (x, y + .02, 2.27), mirror=True)
        s = Seat((0, y - .45, 2.285), (27.1, 0, 0)); m.box('team' if i != 1 else 'iron', (1.18, .84, .06), **s((1.46, -.01, .02)), mirror=True, bevel=.014); m.box('rust' if i != 1 else 'steel', (1.62, .84, .06), **s((0, -.01, .02)), bevel=.014)
        if i != 1: m.box('dark', (.60, .40, .05), **s((0, -.02, .06)), bevel=.01); m.box('metal', (.50, .06, .05), **s((0, .08, .085))); m.box('metal', (.50, .06, .05), **s((0, -.05, .085))); m.box('metal', (.50, .06, .05), **s((0, -.18, .085)))
        m.bolts('metal', [s.point((x, q, .05)) for x in (.96, 1.96) for q in (-.34, .32)], .028, up=s.up(), mirror=True)
    # gate: two leaves with teeth that slide into the piers
    m.hull('iron', [(x, y, z) for x in (1.36, 2.68) for y, z in ((1.24, .15), (1.80, .15), (1.68, 2.02), (1.42, 2.36), (1.24, 2.36))], mirror=True, bevel=.03); m.hull('iron', [(x, y, z) for x in (-1.40, 1.40) for y, z in ((1.24, 1.86), (1.69, 1.86), (1.68, 2.02), (1.42, 2.36), (1.24, 2.36))], bevel=.02)
    m.hull('steel', [(x, y, z) for x in (1.33, 1.56) for y, z in ((1.68, .15), (1.90, .15), (1.79, 1.94), (1.62, 1.94))], mirror=True, bevel=.024); m.hull('steel', [(x, y, z) for x in (-1.62, 1.62) for y, z in ((1.62, 1.84), (1.82, 1.86), (1.79, 2.04), (1.60, 2.04))], bevel=.024)
    for x in (0, .30, .60, .90, 1.20): spike(m, (x, 1.70, 1.90), .30, .080, (166, 0, 0), sides=4, **(dict(mirror=True) if x else {}))
    m.bolts('metal', [(1.445, 1.90 - (z - .15) * .061, z) for z in (.35, .75, 1.15, 1.55)] + [(x, 1.812, 1.95) for x in (.25, .75, 1.25)], .034, up=(0, 1, 0), mirror=True)
    d = m.part('leaf', 'door', (.7, 1.5, 1.0), axis=(1, 0, 0), value=1.31); n = 6; edge = [q for i in range(n) for q in ((.005, .17 + 1.68 * i / n), (.15, .17 + 1.68 * (i + .5) / n))] + [(.005, 1.85)]
    panel(m, 'rust', edge + [(1.36, 1.85), (1.36, .17)], 1.46, 1.54, part=d, mirror=True)
    for z in (.45, 1.01, 1.57): m.box('steel', (1.14, .05, .13), (.77, 1.555, z), part=d, mirror=True, bevel=.012); m.bolts('metal', [(x, 1.58, z) for x in (.30, .62, .94)], .028, up=(0, 1, 0), part=d, mirror=True)
    s = wall(90, (0, 1.565, 2.20), 37.5); m.box('steel', (.34, .36, .09), **s((-2.44, 0, .02)), mirror=True, bevel=.02)
    lamps(m, 2.10, 1.70, 1.62, .11); m.box('iron', (.66, .06, .50), (2.10, 1.735, 1.10), rot=(3, 0, 0), mirror=True, bevel=.02); grille(m, wall(90, (2.10, 1.765, .95), 3), .50, .30, 4, 'steel', .05, .05, bevel=.012, mirror=True)
    # crane over the gate: the trolley hangs from the beam and runs along it
    y = 2.02; m.hull('iron', [(x, q, z) for x in (2.16, 2.36) for q, z in ((1.36, 2.20), (1.30, 2.74), (1.52, 2.10), (2.16, 2.50), (2.16, 2.74))], mirror=True, bevel=.022); m.box('steel', (.30, .46, .07), (2.26, y, 2.765), mirror=True, bevel=.018)
    m.box('steel', (4.90, .34, .055), (0, y, 2.785), bevel=.014); m.box('rust', (4.90, .12, .17), (0, y, 2.675)); m.box('steel', (4.90, .26, .055), (0, y, 2.565), bevel=.014)
    for x in (0, 1.38): m.box('team', (1.32, .29, .04), (x, y, 2.815), bevel=.012, **(dict(mirror=True) if x else {})); m.bolts('metal', [(x + a, y, 2.837) for a in (-.58, .58)], .026, **(dict(mirror=True) if x else dict(sym=False)))
    for x in (.35, 1.05, 1.75): m.box('steel', (.05, .20, .17), (x, y, 2.675), mirror=True, bevel=.01)
    t = m.part('trolley', 'pump', (-1.70, y, 2.5), axis=(1, 0, 0), value=3.4); k = dict(part=t, sym=False); m.box('iron', (.52, .42, .11), (-1.70, y, 2.475), bevel=.02, **k); m.box('iron', (.52, .07, .40), (-1.70, y + .235, 2.62), bevel=.02, **k); m.cyl('brass', .115, .40, (-1.90, y + .35, 2.62), axis='x', sides=12, bevel=.022, **k); turned(m, 'iron', [(.10, -.03), (.145, -.024), (.145, .024), (.10, .03)], sides=12, part=t, smooth=40, **Seat((-1.70, y + .35, 2.62), (0, 90, 0))())
    chain(m, (-1.70, y + .10, 2.42), (-1.70, y + .10, 2.14), 0, .12, part=t); m.box('steel', (.22, .18, .14), (-1.70, y + .10, 2.08), bevel=.018, **k); m.tube('bare', [(-1.70 + a, y + .10, z) for a, z in ((0, 2.02), (0, 1.95), (.10, 1.87), (.08, 1.75), (-.04, 1.73), (-.11, 1.81))], [.035, .038, .045, .042, .032, .014], sides=7, **k)
    # chimneys at the back
    for x, r, h in ((-1.72, .27, 1.12), (-.98, .21, .92), (1.72, .24, 1.02)): m.box('iron', (r * 3.1, .62, .16), (x, -2.02, 2.06), bevel=.025, sym=False); chimney(m, Seat((x, -2.02, 2.10)), r, h, (.36, .62), sides=14, sym=False); m.mark('chimney', (x, -2.02, 2.1 + h), aim=(0, 0, 1))
    m.tube('brass', [(-.60, -2.04, 2.10), (-.60, -2.04, 2.22), (1.30, -2.04, 2.22), (1.30, -2.04, 2.10)], .07, sides=8, sym=False)
    m.mark('exit', (0, 3.9, 0)); m.mark('smoke', (1.2, .5, 2.4)); m.mark('smoke', (-1.4, -.5, 2.4)); m.mark('smoke', (0, 1.4, 2.4)); m.mark('lamp', (0, 2.6, .9)); return m


def de_refinery():
    m = Machine('de_refinery', LARGE, 17)
    slab(m, 'cobble', bastion(2.40, 2.22, 1.30, .30), .15)
    # blast furnace
    fx, fy = -1.10, -.80; o = (fx, fy, 0); k = dict(sym=False); side = lambda z: .95 - (z - 1.20) * .31
    m.lathe('cast', [(1.02, .15), (1.02, .60), (.94, .70), (.84, .74), (.98, 1.08), (.95, 1.20), (side(2.24), 2.24), (.62, 2.34)], o, sides=22, smooth=40, **k); m.lathe('steel', [(.62, 2.30), (.80, 2.36), (.80, 2.46), (.60, 2.50)], o, sides=22, smooth=30, **k)
    m.lathe('iron', [(.56, 2.46), (.46, 2.60), (.36, 2.92), (.44, 2.98), (.44, 3.08), (.34, 3.08), (.30, 2.94), (0, 2.94)], o, sides=16, smooth=40, **k); m.cyl('embers', .30, .02, (fx, fy, 2.95), sides=12, **k)
    for z in (1.40, 1.90): turned(m, 'steel', [(side(z) - .02, z - .06), (side(z) + .05, z - .05), (side(z) + .035, z + .05), (side(z) - .03, z + .06)], o, sides=22, smooth=40)
    first = m.count(); m.bolts('metal', [(fx + side(1.4) + .045, fy, 1.40)], .032, up=(1, 0, .2), **k); last = m.count(); m.repeat(first, turns=[30 * i for i in range(1, 12)], about=o, last=last)
    for a in (0, 90, 180, 270): turned(m, 'team', [(side(1.47) + .005, 1.47), (side(1.47) + .045, 1.475), (side(1.83) + .045, 1.825), (side(1.83) + .005, 1.83)], o, start=a + 6, span=78, sides=6, bevel=.010)
    pipe = [(1.17 + .085 * math.cos(a), 1.00 + .085 * math.sin(a)) for a in (math.pi / 4 * i for i in range(8))]; turned(m, 'brass', pipe, o, sides=22, smooth=60); first = m.count(); m.tube('brass', [(fx + 1.13, fy, .95), (fx + 1.06, fy, .82), (fx + .86, fy, .78)], [.055, .055, .040], sides=6, **k); last = m.count(); m.repeat(first, turns=[45 * i for i in range(1, 8)], about=o, last=last)
    # tap hole, channel of molten metal and moulds
    m.hull('steel', [(fx + a, b, c) for a in (-.34, .34) for b, c in ((fy + .80, .15), (fy + 1.16, .15), (fy + 1.08, .66), (fy + .80, .70))], bevel=.024, **k); m.box('glow', (.36, .03, .34), (fx, fy + 1.135, .36), rot=(10, 0, 0), **k); m.box('dark', (.44, .10, .07), (fx, fy + 1.12, .57), bevel=.014, **k)
    y0, y1 = fy + 1.10, 2.02; m.box('glow', (.24, y1 - y0, .03), (fx, (y0 + y1) / 2, .235), **k)
    for a in (-.165, .165): m.box('iron', (.09, y1 - y0, .16), (fx + a, (y0 + y1) / 2, .22), bevel=.018, **k)
    first = m.count(); m.box('iron', (.80, .36, .10), (fx + .62, .72, .19), bevel=.016, **k); m.box('lava', (.66, .22, .02), (fx + .62, .72, .243), **k); m.box('glow', (.20, .10, .02), (fx + .22, .72, .25), **k); last = m.count()
    m.repeat(first, (0, .48, 0), last=last); m.repeat(first, (0, .96, 0), last=last); m.repeat(first, (-1.24, .24, 0), last=last); m.repeat(first, (-1.24, .72, 0), last=last)
    for i, (a, b) in enumerate(((-1.72, 2.0), (-1.72, .52))): m.box('steel', (.56, .15, .11), (a, b - .05, .20), bevel=.014, **k); m.box('steel', (.56, .15, .11), (a + .02, b + .12, .20), bevel=.014, **k); m.box('steel', (.54, .15, .11), (a, b + .03, .31), bevel=.014, rot=(0, 0, 4), **k)
    # bay for the harvesters under a spiked portal
    bx, w = 1.24, 1.10; slab(m, 'deck', rect(bx - w, -.12, bx + w, 2.36), .18, .14, 1., bevel=.012); m.box('dark', (1.90, .84, .02), (bx, .40, .185), **k)
    for i in range(7): m.box('metal', (1.84, .055, .05), (bx, .06 + .115 * i, .20), **k)
    for a in (-1, 1): m.hull('iron', [(bx + a * q, y, z) for q, y, z in ((1.02, 1.50, .15), (1.02, 2.20, .15), (1.20, 1.50, .15), (1.20, 2.20, .15), (1.03, 1.66, 2.06), (1.03, 2.04, 2.06), (1.18, 1.66, 2.06), (1.18, 2.04, 2.06))], bevel=.028, **k); m.box('steel', (.20, .52, .30), (bx + a * 1.11, 1.85, .60), bevel=.022, **k); m.box('steel', (.07, 1.50, .16), (bx + a * 1.09, .62, .24), bevel=.018, **k)
    m.box('iron', (2.46, .44, .24), (bx, 1.85, 2.06), bevel=.03, **k); m.box('steel', (2.50, .10, .28), (bx, 2.075, 2.05), bevel=.022, **k); m.box('team', (1.90, .36, .05), (bx, 1.84, 2.19), bevel=.014, **k); m.bolts('metal', [(bx + a, b, 2.21) for a in (-.84, .84) for b in (1.74, 1.94)], .028, **k)
    for a in (-1.10, 1.10): spike(m, (bx + a, 1.86, 2.16), .40, .085, sides=8, **k)
    for a in (-.62, 0, .62): spike(m, (bx + a, 2.06, 1.96), .22, .070, (172, 0, 0), sides=4, **k)
    for a in (-.31, .31): m.cyl('hot', .055, .02, (bx + a, 2.125, 2.05), axis='y', sides=8, **k)
    for y in (1.36, 1.64, 1.92): m.plate('bare', [(bx + a, y + b) for a, b in ((0, .10), (-.42, -.26), (-.42, -.38), (0, -.02), (.42, -.38), (.42, -.26))], .17, .20, sym=False)
    # toothed roll that draws the ore in
    p = m.part('roll', 'spin', (bx, .02, .36), axis=(1, 0, 0), value=.5)
    s = Seat((bx - .74, .02, .36), (0, 90, 0)); first = m.count(); gear(m, 'bare', s, .20, .30, 8, .07, .07, part=p, sym=False)
    for i in range(1, 5): m.repeat(first, (.37 * i, 0, 0), rot=(22.5 * (i % 2), 0, 0), about=(bx, .02, .36), last=first + 1)
    m.cyl('dark', .10, 1.86, (bx - .93, .02, .36), axis='x', sides=8, part=p, **k)
    for a in (-1.02, 1.02): m.hull('iron', [(bx + a + b, y, z) for b in (-.07, .07) for y, z in ((-.18, .15), (.30, .15), (.18, .58), (-.14, .58))], bevel=.02, **k)
    m.mark('dock', (bx, 1.25, .18))
    # ore bunkers behind the bay
    first = m.count(); cx, cy = .62, -.72; m.box('gold', (.92, .92, .50), (cx, cy, .44), **k)
    for c, s in ((1, 0), (-1, 0), (0, 1), (0, -1)): m.hull('rust', [(cx + (c * d if c else e), cy + (s * d if s else e), z) for z, d0, half in ((.15, .40, .42), (.98, .50, .53)) for d in (d0, d0 + .05) for e in (-half, half)], bevel=.012, **k); m.box('steel', (.11, 1.16, .10) if c else (.94, .11, .10), (cx + c * .525, cy + s * .525, 1.0), bevel=.018, **k)
    last = m.count(); heap(m, 'gold', (cx - .02, cy, .68), .44, .62, 16)
    m.repeat(first, (1.17, 0, 0), last=last); heap(m, 'gold', (1.79, -.70, .68), .42, .44, 15)
    # skip bridge up to the mouth of the furnace
    a, b = V((.46, -.80, 1.00)), V((fx + .46, -.80, 2.86)); d = b - a; pitch = math.degrees(math.atan2(d.z, -d.x)); s = Seat((a + b) / 2, (0, pitch, 0)); m.box('rust', (d.length + .1, .34, .10), **s(), bevel=.014, **k)
    for q in (-.16, .16): m.box('steel', (d.length + .1, .06, .12), **s((0, q, .06)), bevel=.012, **k)
    for q in range(6): m.box('dark', (.05, .30, .04), **s((-.95 + .38 * q, 0, .06)), **k)
    m.box('iron', (.12, .30, .86), (.02, -.80, 1.10), rot=(0, 8, 0), bevel=.018, **k); u = d.normalized(); c = m.part('skip', 'pump', tuple(a), axis=tuple(u), value=d.length * .84); s = Seat(a + u * .10, (0, pitch, 0)); m.box('iron', (.34, .26, .18), **s((0, 0, .20)), bevel=.018, part=c, **k); nugget(m, s.point((.0, .02, .30)), .13, part=c); nugget(m, s.point((-.08, -.05, .29)), .10, part=c)
    # hot stoves and a chimney along the back
    x, y = .46, -1.80; first = m.count(); m.lathe('cast', [(.40, .15), (.40, .30), (.34, .36), (.34, 1.24)], (x, y, 0), sides=16, smooth=40, **k); m.lathe('team', [(.34, 1.24), (.34, 1.90), (.31, 2.04)], (x, y, 0), sides=16, smooth=40, **k); m.lathe('team', [(.36, 1.98), (.36, 2.04), (.325, 2.17), (.25, 2.27)], (x, y, 0), sides=16, smooth=60, **k); turned(m, 'steel', [(.22, 2.24), (.27, 2.24), (.265, 2.30), (.21, 2.33)], (x, y, 0), sides=16, smooth=30); m.lathe('cast', [(.21, 2.27), (.21, 2.33), (.13, 2.40), (0, 2.42)], (x, y, 0), sides=12, smooth=50, **k); m.cyl('brass', .06, .10, (x, y, 2.39), sides=8, bevel=.014, **k)
    first_rib = m.count(); m.tube('steel', [(x + .365, y, 2.02), (x + .335, y, 2.16), (x + .25, y, 2.28)], .026, sides=4, smooth=10, **k); m.repeat(first_rib, turns=[60 * i for i in range(1, 6)], about=(x, y, 0), last=first_rib + 1)
    for z in (.62, 1.24, 1.90): turned(m, 'steel', [(.32, z - .05), (.38, z - .04), (.38, z + .04), (.32, z + .05)], (x, y, 0), sides=16, smooth=40)
    grille(m, wall(90, (x, y + .37, .44), 0), .22, .16, 3, 'steel', .04, .05, bevel=.01, **k); last = m.count(); m.repeat(first, (.76, 0, 0), last=last); m.repeat(first, (1.52, 0, 0), last=last)
    m.tube('brass', [(2.10, y + .42, .98), (.30, y + .42, .98), (-.10, y + .52, .98), (-.28, fy - .55, .99)], .085, sides=8, **k); m.tube('cast', [(fx + .10, fy - .30, 2.76), (fx + .30, fy - .72, 2.86), (-.30, y + .12, 2.60), (-.16, y, 2.10), (-.16, y, .20)], .115, sides=9, smooth=50, **k)
    chimney(m, Seat((-1.98, -1.98, .14)), .24, 3.12, (.16, .38, .58, .76), sides=14, **k); m.mark('chimney', (-1.98, -1.98, 3.26), aim=(0, 0, 1)); m.mark('chimney', (fx, fy, 3.1), aim=(0, 0, 1))
    m.mark('smoke', (fx, fy, 2.3)); m.mark('smoke', (1.3, -1.7, 2.2)); m.mark('smoke', (1.2, 1.8, 2.2)); m.mark('lamp', (fx, 1.0, .6)); return m


def de_turret():
    m = Machine('de_turret', PALETTE, 18)
    # a cog wheel in the ground, leaning plates on it, long spikes in the gaps
    slab(m, 'iron', cog(.85, 12, .09), .14, bevel=.014); m.lathe('dark', [(.66, .12), (.52, .42), (.40, .42)], sides=16)
    first = m.count(); slope(m, 'rust', along(0), (-.235, .235, .665, .13), (-.180, .180, .520, .42), .055, bevel=.012, sym=False); m.bolts('metal', [(.690, y, .21) for y in (-.15, .15)], .022, up=(.9, 0, .45), sym=False); around(m, first, 8)
    first = m.count(); s = Seat((0, 0, 0), (0, 0, 22.5)); m.cyl('iron', .095, .10, sides=8, bevel=.012, sym=False, **s((.560, 0, .235), (0, 62, 0))); m.cyl('bare', .070, .33, r2=.004, sides=7, sym=False, **s((.600, 0, .257), (0, 62, 0))); around(m, first, 8)
    turned(m, 'steel', [(.47, .40), (.585, .41), (.57, .475), (.47, .485)], sides=24, smooth=30)
    # cupola: eight leaning plates with open joints, bolted to a steel collar
    t = m.part('turret', 'turret', (0, 0, .48)); m.cyl('dark', .53, .05, (0, 0, .47), sides=20, part=t); block(m, 'dark', octagon(.50), octagon(.31), .51, 1.00, part=t)
    m.plate('steel', octagon(.575), .51, .585, .012, bevel=.012, part=t)
    for facing, material in ((0, 'team'), (45, 'iron'), (-45, 'team'), (-90, 'iron')): slope(m, material, along(facing), (-.205, .205, .505, .585), (-.128, .128, .318, 1.01), .055, bevel=.012, part=t, mirror=facing > -90); f = along(facing); m.bolts('metal', [f(u, .505 + .056 - (z - .585) * .44, z) for u, z in ((-.13, .67), (.13, .67), (-.085, .93), (.085, .93))], .021, up=f(0, .92, .40), part=t, mirror=facing > -90)
    m.plate('steel', octagon(.345), .985, 1.055, .035, bevel=.012, part=t)
    # the commander looks out of a hatch behind the gun
    m.cyl('iron', .165, .10, (0, -.08, 1.05), sides=12, part=t, bevel=.014); m.cyl('steel', .185, .035, (0, -.08, 1.145), sides=12, part=t, bevel=.012); m.box('dark', (.05, .22, .025), (0, -.08, 1.185), part=t)
    for a in (35, 90, 145): m.box('hot', (.09, .02, .040), (.164 * math.cos(math.radians(a)), -.08 + .164 * math.sin(math.radians(a)), 1.105), rot=(0, 0, a - 90), part=t, sym=False)
    # stove at the back: it heats the crew and balances the gun
    m.box('iron', (.50, .28, .36), (0, -.60, .745), taper=(.03, .02), part=t, bevel=.018); grille(m, Seat((0, -.605, .930)), .30, .15, 4, 'steel', .050, .035, middle=True, part=t); chimney(m, Seat((.31, -.42, .70), (9, 9, 0)), .072, .62, (.45, .70), sides=10, part=t, sym=False)
    # one thick gun between two brass cylinders that take its recoil
    m.hull('iron', [(x, y, z) for w, y, z in ((.30, .26, .56), (.27, .62, .58), (.26, .26, 1.03), (.22, .54, 1.02), (.24, .64, .84)) for x in (-w, w)], part=t, bevel=.020)
    m.hull('team', [(x, y, z) for w, y, z in ((.200, .365, 1.01), (.180, .525, 1.00), (.185, .370, 1.056), (.165, .515, 1.048)) for x in (-w, w)], part=t, bevel=.009)
    g = m.part('gun', 'gun', (0, .30, .81), t, (1, 0, 0), .16); m.box('steel', (.40, .10, .36), (0, .665, .81), bevel=.024, part=g); m.lathe('gun', [(.175, 0), (.175, .10), (.152, .14), (.148, .44)], (0, .70, .81), axis='y', sides=16, smooth=40, part=g)
    turned(m, 'brass', [(.14, -.026), (.184, -.020), (.184, .020), (.14, .026)], sides=16, smooth=40, part=g, **Seat((0, .93, .81), (-90, 0, 0))()); m.cyl('brass', .055, .26, (.128, .70, .965), axis='y', sides=9, bevel=.012, part=g, mirror=True); m.cyl('bare', .028, .22, (.128, .90, .965), axis='y', sides=7, part=g, mirror=True)
    # muzzle brake: a block with ports to the sides
    m.box('steel', (.40, .27, .34), (0, 1.205, .81), taper=(.03, .015), bevel=.036, part=g); m.lathe('gun', [(.165, 0), (.165, .06), (.148, .085), (.112, .085), (.100, .01), (0, .01)], (0, 1.325, .81), axis='y', sides=16, smooth=30, part=g)
    for y in (1.155, 1.245): m.box('dark', (.42, .042, .16), (0, y, .81), part=g)
    m.mark('muzzle', (0, 1.41, .81), g); m.mark('smoke', (0, 0, 1.0)); return m


def de_aaturret():
    m = Machine('de_aaturret', PALETTE, 19)
    slab(m, 'iron', cog(.85, 12, .09), .14, bevel=.014); m.cyl('deck', .64, .03, (0, 0, .13), sides=24)
    # parapet: bright plates between iron posts with points
    first = m.count(); turned(m, 'steel', [(.61, .13), (.80, .13), (.72, .40), (.63, .40)], start=-19, span=38, sides=3, bevel=.012, smooth=20); m.bolts('metal', [(.765 * math.cos(a), .765 * math.sin(a), .27) for a in (-.24, .24)], .022, up=(1, 0, .3), sym=False); around(m, first, 8)
    first = m.count(); s = Seat((0, 0, 0), (0, 0, 22.5)); m.hull('iron', [s.point((x, y, z)) for y in (-.06, .06) for x, z in ((.60, .13), (.84, .13), (.81, .28), (.75, .48), (.60, .48))], bevel=.012, sym=False); m.cyl('bare', .060, .28, r2=.004, sides=6, sym=False, **s((.68, 0, .46), (0, 16, 0))); around(m, first, 8)
    # pedestal on a toothed ring
    t = m.part('turret', 'turret', (0, 0, .16)); m.cyl('dark', .50, .05, (0, 0, .155), sides=20, part=t); gear(m, 'brass', Seat((0, 0, .235)), .57, .07, 18, .06, .10, part=t); m.lathe('cast', [(.44, .20), (.42, .28), (.30, .42), (.27, .62), (0, .62)], sides=16, part=t, smooth=40)
    # the gunner's armoured cab between the guns, plates in team colour on iron
    side = lambda y0, z0, y1, z1, w0, w1, d: [(x, y + a * d[0], z + a * d[1]) for a in (0, 1) for y, z, w in ((y0, z0, w0), (y1, z1, w1)) for x in (-w, w)]
    m.hull('iron', [(x, y, z) for w, y, z in ((.23, .28, .54), (.23, -.46, .54), (.20, .06, 1.20), (.20, -.26, 1.20)) for x in (-w, w)], part=t, bevel=.014)
    m.hull('team', side(.250, .60, .120, .99, .19, .175, (.032, .010)), part=t, bevel=.010); m.hull('team', side(-.445, .60, -.285, 1.15, .19, .165, (-.032, .010)), part=t, bevel=.010); m.box('team', (.33, .27, .034), (0, -.10, 1.21), part=t, bevel=.010)
    m.box('hot', (.27, .014, .055), (0, .108, 1.075), rot=(18, 0, 0), part=t); m.box('steel', (.40, .11, .030), (0, .105, 1.150), rot=(-14, 0, 0), part=t, bevel=.008); m.bolts('metal', [(.15, y, z) for y, z in ((.268, .66), (-.460, .67))], .018, up=(0, 0, 1), part=t, mirror=True)
    # two guns on each side of it, on one axle
    tilt, o = 26, (0, -.08, .94); m.cyl('metal', .075, .84, (-.42, *o[1:]), axis='x', sides=12, part=t); g = m.part('guns', 'gun', o, t, (1, 0, 0), .10); s = Seat(o, (tilt - 90, 0, 0)); c, i = math.cos(math.radians(tilt)), math.sin(math.radians(tilt))
    m.box('iron', (.23, .46, .40), **s((.40, 0, -.02)), part=g, mirror=True, bevel=.016); m.box('team', (.19, .03, .32), **s((.40, -.24, -.04)), part=g, mirror=True, bevel=.008)
    m.lathe('brass', [(.10, 0), (.165, .015), (.165, .10), (.11, .12), (.11, .14), (0, .14)], (.51, *o[1:]), axis='x', sides=14, part=g, mirror=True, smooth=40)
    pair = ((.340, -.12), (.475, .12))
    for x, d in pair: flak(m, Seat(s.point((x, d, .16)), (tilt - 90, 0, 0)), .82, .070, g, mirror=True)
    m.hull('steel', [s.point((x, y, z)) for x, y in ((.26, -.22), (.32, -.29), (.50, -.29), (.58, -.20), (.58, .18), (.50, .27), (.26, .27)) for z in (.27, .305)], part=g, mirror=True, bevel=.010); m.bolts('metal', [s.point((x, y, .306)) for x, y in ((.31, -.22), (.52, -.22), (.52, .20), (.31, .20))], .018, up=s.up(), part=g, mirror=True)
    for a, (x, d) in ((-1, pair[0]), (1, pair[1]), (1, pair[0]), (-1, pair[1])): m.mark('muzzle', tuple(s.point((a * x, d, .99))), g, aim=(0, c, i))
    m.mark('smoke', (0, 0, .9)); return m


def de_airpad():
    m = Machine('de_airpad', LARGE, 20)
    slab(m, 'cobble', square(2.60, .52), .15)
    # deck on trusses
    cx, cy, r, z = -.38, .42, 2.04, .66; plan = lambda q, cut=.74: [(cx + x, cy + y) for x, y in square(q, cut)]; k = dict(sym=False)
    block(m, 'deck', plan(r - .05), plan(r - .05), z - .06, z, bevel=.012, **k); edge = plan(r)
    for i, a in enumerate(edge):
        b = edge[(i + 1) % 8]; d = V(b) - V(a); s = Seat((*((V(a) + V(b)) / 2), z - .02), (0, 0, math.degrees(math.atan2(d.y, d.x)))); m.box('steel', (d.length + .02, .10, .16), **s(), bevel=.02, **k)
        if i in (3, 4, 5): continue
        n = round(d.length / .52)
        for j in range(n + 1):
            p = V(a).lerp(V(b), min(max(j / n, .02), .98)); m.box('iron', (.11, .11, z - .26), (p.x * .985, p.y * .985, .15 + (z - .26) / 2), rot=s()['rot'], **k)
            if j < n: q = V(a).lerp(V(b), (j + 1) / n); w = (q - p).length; m.box('rust', (math.hypot(w, .34), .05, .055), ((p.x + q.x) / 2 * .985, (p.y + q.y) / 2 * .985, .34), rot=(0, (1 if j % 2 else -1) * math.degrees(math.atan2(.34, w)), s()['rot'][2]), **k)
    # landing ring in team colour around a blast grate
    for i in range(4): turned(m, 'team', [(1.12, z - .01), (1.45, z - .01), (1.45, z + .022), (1.12, z + .022)], (cx, cy, 0), start=9 + 90 * i, span=72, sides=7, bevel=.006); m.box('bare', (.46, .10, .022), (cx + 1.60 * math.cos(math.pi / 2 * i), cy + 1.60 * math.sin(math.pi / 2 * i), z + .01), rot=(0, 0, 90 * i), bevel=.006, **k)
    for x, y in ((1, 1), (-1, 1), (-1, -1), (1, -1)): p = [(cx + x * a, cy + y * b) for a, b in ((1.90, .56), (1.90, 1.28), (1.28, 1.90), (.56, 1.90))]; m.plate('rust', p if x * y > 0 else p[::-1], z - .01, z + .016, bevel=.006, **k)
    m.box('steel', (1.10, 1.10, .05), (cx, cy, z + .005), bevel=.014, **k); m.box('glow', (.92, .92, .02), (cx, cy, z + .024), **k)
    for i in range(8): m.box('dark', (.92, .075, .05), (cx, cy - .402 + .115 * i, z + .035), **k)
    first = m.count(); brazier(m, (cx + 1.62, cy + 1.62, z - .01), .15, .46, sym=False); last = m.count()
    for x, y in ((-3.24, 0), (0, -3.24), (-3.24, -3.24)): m.repeat(first, (x, y, 0), last=last)
    for x in (-.55, .55): m.mark('lamp', (cx + 2.9 * x, cy + 1.62, 1.1))
    # fuel boiler across the back
    y, h = -2.02, .60; m.lathe('cast', [(0, -1.02), (.16, -1.01), (.30, -.93), (.37, -.78), (.37, .78), (.30, .93), (.16, 1.01), (0, 1.02)], (-.95, y, h), axis='x', sides=18, smooth=50, **k)
    for x in (-1.60, -1.17, -.73, -.30): turned(m, 'steel', [(.35, -.04), (.41, -.03), (.41, .03), (.35, .04)], sides=18, smooth=40, **Seat((x, y, h), (0, 90, 0))())
    turned(m, 'team', [(.365, -.17), (.402, -.16), (.402, .16), (.365, .17)], start=120, span=120, sides=8, bevel=.010, **Seat((-.95, y, h), (0, 90, 0))()); m.lathe('brass', [(.08, 0), (.08, .07), (.12, .08), (.12, .12), (.06, .17), (0, .17)], (-1.38, y, h + .34), sides=10, **k); m.lathe('brass', [(.08, 0), (.08, .07), (.12, .08), (.12, .12), (.06, .17), (0, .17)], (-.51, y, h + .34), sides=10, **k)
    for x in (-1.62, -.28): m.box('iron', (.16, .62, .34), (x, y, .31), bevel=.02, **k)
    m.tube('rubber', [(.05, y, h), (.22, y + .02, h - .05), (.30, y + .30, .40), (.20, y + .52, .52)], .07, sides=8, smooth=60, **k); chimney(m, Seat((-2.20, -1.98, .14)), .19, 1.86, (.3, .62), **k); m.mark('chimney', (-2.20, -1.98, 2.0), aim=(0, 0, 1))
    # crooked control tower with a bent iron hat
    tx, ty = 1.80, -1.78; m.box('iron', (1.24, 1.20, .80), (tx, ty, .52), bevel=.03, taper=(.08, .08), **k); m.box('steel', (1.16, 1.12, .08), (tx, ty, .94), bevel=.022, **k); grille(m, wall(90, (tx, ty + .585, .52), 6), .50, .32, 4, 'steel', .06, .05, bevel=.014, **k)
    a = Seat((tx, ty, .96), (4, -6, 0)); m.hull('rust', [(x, y, q) for q, w in ((0, .40), (.66, .31)) for x in (-w, w) for y in (-w, w)], bevel=.022, **a(), **k)
    for x in (-.35, .35): m.tube('brass', [(x, .38, .02), (x * .8, .32, .62)], .05, sides=7, **a(), **k)
    b = Seat(a.point((0, 0, .64)), (7, 9, 12)); m.box('steel', (1.06, .92, .08), **b((0, 0, .04)), bevel=.02, **k); room = lambda grow, z0, z1: [(x * (.40 + grow + (z - .08) * .20), y * (.33 + grow + (z - .08) * .20), z) for z in (z0, z1) for x in (-1, 1) for y in (-1, 1)]
    m.hull('iron', room(0, .08, .56), **b(), bevel=.02, **k); m.hull('hot', room(.012, .24, .46), **b(), **k)
    for x in (-.30, -.10, .10, .30): m.box('iron', (.06, .80, .30), **b((x, 0, .35)), **k)
    for y in (-.22, 0, .22): m.box('iron', (.94, .06, .30), **b((0, y, .35)), **k)
    m.hull('steel', [(x * w, y * d, z) for w, d, z in ((.62, .55, .54), (.62, .55, .62), (.54, .47, .68)) for x in (-1, 1) for y in (-1, 1)], **b(), bevel=.02, **k); m.box('dark', (.94, .80, .03), **b((0, 0, .685)), **k); m.box('team', (.86, .72, .05), **b((0, 0, .70)), bevel=.014, **k); m.bolts('metal', [b.point((x, y, .727)) for x in (-.36, .36) for y in (-.29, .29)], .028, up=b.up(), **k)
    for x in (-.55, .55): m.cyl('bare', .055, .42, r2=.004, sides=6, **b((x, -.44, .60), (12, x * 30, 0)), **k)
    m.cyl('iron', .12, .10, sides=10, bevel=.014, **b((.18, -.10, .72)), **k); m.lathe('brass', [(.05, 0), (.07, .12), (.15, .26), (.16, .28), (.11, .24), (0, .16)], sides=10, smooth=60, **b((.18, -.10, .86), (-62, 0, 20)), **k)
    # bombs beside the deck, one hangs from a derrick
    first = m.count(); x, h = 1.98, .36; m.lathe('rust', [(.02, -.48), (.11, -.46), (.18, -.30), (.195, .06), (.17, .28)], (x, .72, h), axis='y', sides=12, smooth=50, **k); m.lathe('bare', [(.175, .26), (.15, .38), (.06, .49), (0, .50)], (x, .72, h), axis='y', sides=12, smooth=50, **k); turned(m, 'dark', [(.18, -.03), (.21, -.024), (.21, .024), (.18, .03)], sides=12, smooth=40, **Seat((x, .70, h), (-90, 0, 0))()); m.box('bare', (.018, .22, .34), (x, .30, h), **k); m.box('bare', (.34, .22, .018), (x, .30, h), **k); last = m.count()
    m.repeat(first, (.40, .04, 0), last=last); m.box('iron', (.86, .10, .12), (2.18, .52, .20), bevel=.014, **k); m.box('iron', (.86, .10, .12), (2.18, .98, .20), bevel=.014, **k)
    m.box('iron', (.46, .46, .22), (2.24, -.50, .25), bevel=.022, **k); m.tube('iron', [(2.24, -.50, .30), (2.24, -.50, 1.42)], .075, sides=6, smooth=10, **k); m.tube('rust', [(2.24, -.78, 1.24), (2.22, .80, 1.62)], .050, sides=4, smooth=10, **k); m.tube('metal', [(2.24, -.50, .62), (2.23, .16, 1.42)], .032, sides=4, smooth=10, **k); m.box('steel', (.26, .30, .24), (2.24, -.78, 1.22), bevel=.02, **k)
    c = m.part('load', 'sway', (2.22, .76, 1.60), axis=(1, 0, 0), value=4.); chain(m, (2.22, .76, 1.60), (2.22, .76, 1.06), 0, .11, part=c); m.repeat(first, (2.22 - x, .06, .88 - h), c, last=last)
    m.mark('pad', (cx, cy, z)); m.mark('exit', (cx, cy, z)); m.mark('smoke', (-.9, -2.0, 1.0)); m.mark('smoke', (1.8, -1.8, 1.9)); m.mark('smoke', (.6, 1.0, .7)); return m


def funnel(m, s, r, **k):
    """A great horn of brass: iron inside, a broad rim in team colour, a dark throat."""
    q = lambda *line: [(a * r, b * r) for a, b in line]; m.lathe('brass', q((.075, -.10), (.085, .10), (.12, .28), (.19, .44), (.31, .57), (.375, .60), (.20, .40), (0, .20)), sides=18, smooth=60, **s(), **k)
    turned(m, 'flag', q((.27, .52), (.385, .60), (.392, .612), (.365, .620), (.27, .555)), sides=18, smooth=60, **s(), **k); m.lathe('metal', q((0, .22), (.28, .525), (.275, .555), (.18, .447), (.11, .32), (0, .27)), sides=18, smooth=60, **s(), **k); m.cyl('dark', .125 * r, .012, sides=10, **s((0, 0, .340 * r)), **k)


def de_radar():
    m = Machine('de_radar', LARGE, 21)
    slab(m, 'cobble', cog(1.60, 16, .13), .15)
    # bunker with eight leaning walls
    block(m, 'dark', octagon(1.14), octagon(.98), .15, .86)
    for a in (0, 45, -45, 90, -90):
        side = dict(mirror=True) if abs(a) < 90 else {}; f = along(a)
        slope(m, 'iron' if a % 90 == 0 else 'rust', f, (-.40, .40, 1.14, .15), (-.34, .34, 1.00, .80), .09, bevel=.022, **side)
    first = m.count(); f = along(22.5); m.hull('steel', [f(u, o, z) for u in (-.075, .075) for o, z in ((1.1, .15), (1.44, .15), (1.38, .34), (1.17, .96), (1.0, .96))], mirror=True, bevel=.022); m.repeat(first, turns=(45, -45, -90))
    slab(m, 'iron', octagon(1.10), .95, .80, .955, bevel=.026); block(m, 'deck', octagon(.95), octagon(.95), .94, .965)
    for a in (45, 0, -45): f = along(a); m.hull('team', [f(u, o, z) for u, o in ((-.32, .92), (.32, .92), (-.20, .62), (.20, .62)) for z in (.96, 1.005)], mirror=True, bevel=.012)
    m.hull('steel', [(x, y, z) for x in (-.34, .34) for y, z in ((1.0, .15), (1.42, .15), (1.30, .82), (1.0, .82))], bevel=.026); grille(m, wall(90, (0, 1.375, .46), 9), .36, .36, 4, 'iron', .05, .05, bevel=.012, middle=True)
    # lattice tower
    q0, q1, z0, z1 = .60, .26, .95, 3.06; at = lambda z: q0 + (q1 - q0) * (z - z0) / (z1 - z0); levels = (z0, 1.66, 2.36, z1); k = dict(sym=False)
    for sy in (1, -1): m.tube('iron', [(q0, sy * q0, z0), (q1, sy * q1, z1)], .062, sides=4, mirror=True, smooth=10); m.box('steel', (.24, .24, .14), (q0, sy * q0, 1.0), bevel=.02, mirror=True)
    first = m.count()
    for a, b in zip(levels, levels[1:]):
        m.tube('rust', [(at(a), -at(a), a), (at(b), at(b), b)], .030, sides=4, smooth=10, **k); m.tube('rust', [(at(a), at(a), a), (at(b), -at(b), b)], .030, sides=4, smooth=10, **k)
        if b < z1: m.box('steel', (.055, 2 * at(b) + .08, .07), (at(b), 0, b), bevel=.012, **k)
    last = m.count(); m.repeat(first, turns=(90, 180, 270), last=last); m.cyl('brass', .055, 2.1, (0, 0, .96), sides=8)
    for z in (1.35, 1.72, 2.09, 2.46): m.lathe('steel', [(.05, 0), (.13, .03), (.13, .06), (.05, .09)], (0, 0, z), sides=10)
    m.plate('iron', square(.42, .12), z1 - .02, z1 + .07, bevel=.02); m.plate('steel', square(.34, .10), z1 + .06, z1 + .10, bevel=.014)
    for sy in (1, -1): m.box('hot', (.07, .07, .08), (.37, .37 * sy, z1 + .11), mirror=True)
    # turning head with great horns
    t = m.part('horns', 'spin', (0, 0, z1 + .1), value=.08); m.cyl('cast', .20, .14, (0, 0, z1 + .09), sides=14, bevel=.02, part=t); m.box('iron', (.94, .20, .16), (0, -.02, z1 + .29), bevel=.022, part=t); o = V((.42, -.16, z1 + .44)); s = Seat(o, (-72, 0, 0))
    funnel(m, s, 1.12, part=t, mirror=True); m.cyl('iron', .135, .18, sides=12, bevel=.018, part=t, mirror=True, **s((0, 0, -.25)))
    s = Seat((0, .02, z1 + .42), (68, 0, 0)); funnel(m, s, .80, part=t)
    m.cyl('dark', .045, .16, (0, -.02, z1 + .36), sides=8, part=t); m.cyl('bare', .032, .46, (0, -.02, z1 + .48), r2=.004, sides=6, part=t)
    # generator and pale insulators on the ground
    m.box('iron', (.40, .52, .36), (1.08, -.92, .33), bevel=.022, rot=(0, 0, 40), **k); grille(m, Seat((1.08, -.92, .51), (0, 0, 40)), .20, .26, 4, 'steel', .045, .035, sym=False); chimney(m, Seat((.86, -1.10, .14)), .075, .82, (.6,), sides=10, sym=False); first = m.count(); insulator(m, (-1.02, -1.02, .15), .72, .10, 4, sym=False)
    m.mark('smoke', (.5, .5, 1.1)); m.mark('smoke', (-.4, -.4, 2.2)); m.mark('lamp', (0, 1.6, .5)); return m


def de_lab():
    m = Machine('de_lab', LARGE, 22)
    star = bastion(2.10, 1.94, 1.08, .28); slab(m, 'cobble', star, .15, hole=within(star, .52, .52, -.16)); k = dict(sym=False)
    # a wedge that leans back and carries the great wheel on its face
    body(m, 'dark', [(.98, .15), (.98, .72), (-.42, 2.72), (-.62, 2.72), (-1.55, 1.20), (-1.55, .15)], 1.42)
    m.prism('iron', [(.93, .15), (.93, .70), (-.02, 2.05), (-.02, .15)], .05, x=1.46, mirror=True, bevel=.022); m.prism('rust', [(-.08, .15), (-.08, 2.13), (-.42, 2.60), (-.60, 2.60), (-1.50, 1.14), (-1.50, .15)], .05, x=1.46, mirror=True, bevel=.022)
    for y, h in ((.62, .98), (-.05, 1.72), (-.80, 1.90)): m.hull('steel', [(x, y + a, z) for a in (-.07, .07) for x, z in ((1.44, .15), (1.90, .15), (1.84, .36), (1.58, h), (1.44, h))], mirror=True, bevel=.022); spike(m, (1.52, y, h - .02), .32, .07, sides=6, mirror=True)
    grille(m, wall(0, (1.515, -.42, .92), 0), .40, .62, 4, 'steel', .07, .06, bevel=.016, mirror=True)
    w = wall(270, (0, -1.09, 1.96), 31.5)
    m.box('iron', (1.40, 1.70, .07), **w((.75, 0, .03)), mirror=True, bevel=.02); m.box('dark', (.70, .50, .06), **w((.75, .1, .06)), mirror=True)
    m.box('iron', (3.10, .36, .16), (0, -.545, 2.76), bevel=.028); m.box('team', (.80, .29, .05), (0, -.545, 2.845), bevel=.014); m.box('team', (.70, .29, .05), (.96, -.545, 2.845), mirror=True, bevel=.014); m.box('steel', (.24, .42, .24), (1.46, -.585, 2.76), mirror=True, bevel=.024)
    for x in (.50, 1.46): spike(m, (x, -.55, 2.83), .34, .075, sides=8, mirror=True)
    # the face: plates in team colour around a window that glows behind bars
    f = wall(90, (0, .28, 1.72), 35); arc = lambda r, a, b, n: [(r * math.cos(math.radians(a + (b - a) * i / n)), r * math.sin(math.radians(a + (b - a) * i / n))) for i in range(n + 1)]; m.box('steel', (.15, 2.50, .15), **f((1.455, 0, .05)), mirror=True, bevel=.022); m.box('steel', (2.80, .12, .13), **f((0, -1.19, .05)), bevel=.02)
    for a in (1, -1): m.plate('team', [(1.365, 1.18 * a), (1.365, .16 * a)] + [(x, y * a) for x, y in arc(1.34, 8, 60, 5)], .0, .07, bevel=.014, **f(), mirror=True); m.bolts('metal', [f.point((x, y * a, .072)) for x, y in ((1.28, 1.08), (1.28, .52), (.86, 1.10))], .032, up=f.up(), mirror=True)
    m.cyl('glow', .96, .02, sides=26, **f((0, 0, .0)), **k); turned(m, 'iron', [(.90, 0), (1.30, 0), (1.30, .05), (.96, .09), (.90, .09)], sides=30, smooth=30, **f(), **k)
    for i in range(6): m.box('dark', (.07, 1.84, .05), **f((0, 0, .04), (0, 0, 30 * i)), **k)
    turned(m, 'dark', [(.50, .01), (.57, .01), (.57, .07), (.50, .07)], sides=20, **f(), **k)
    # great wheel and pinion
    teeth, small, r, tooth = 26, 8, 1.24, .13; pitch = r - tooth / 2; far = pitch * (1 + small / teeth); turn = 146; o = f.point((0, 0, .22)); n = tuple(f.up()); s = Seat(o, f()['rot']); q = m.part('wheel', 'spin', tuple(o), axis=n, value=.03)
    gear(m, 'steel', s, r, .18, teeth, tooth, .20, part=q, **k); turned(m, 'rust', [(.86, -.12), (.97, -.12), (.97, .12), (.86, .12)], sides=26, smooth=30, part=q, bevel=.016, **s(), **k); turned(m, 'iron', [(.15, -.13), (.32, -.13), (.32, .17), (.15, .17)], sides=16, smooth=30, part=q, bevel=.018, **s(), **k); m.cyl('brass', .18, .30, sides=14, bevel=.03, part=q, **s((0, 0, -.06)), **k)
    for i in range(3): m.box('rust', (.16, 1.80, .13), **s((0, 0, 0), (0, 0, 60 * i)), part=q, bevel=.020, **k)
    for i in range(6): m.cyl('brass', .060, .05, sides=8, bevel=.014, part=q, **s(((1.0) * math.cos(math.radians(60 * i + 30)), math.sin(math.radians(60 * i + 30)), .08)), **k)
    a = math.radians(turn); phase = ((turn - 90) * teeth / 360) % 1; start = 180 + turn - ((.5 - phase) % 1) * 360 / small; c = s.point((far * math.cos(a), far * math.sin(a), 0)); e = Seat(c, f()['rot'])
    q = m.part('pinion', 'spin', tuple(c), axis=n, value=-.03 * teeth / small); gear(m, 'metal', e, pitch * small / teeth + tooth / 2, .18, small, tooth, .12, start, part=q, **k); m.cyl('brass', .20, .32, sides=12, bevel=.03, part=q, **e((0, 0, -.14)), **k); m.cyl('cast', .30, .24, sides=14, bevel=.03, **e((0, 0, -.38)), **k)
    # porch between the vats
    m.hull('steel', [(x, y, z) for x in (-.38, .38) for y, z in ((.9, .15), (1.66, .15), (1.56, .74), (1.28, .80), (.9, .70))], bevel=.026); m.box('dark', (.48, .05, .46), (0, 1.605, .40), rot=(9.6, 0, 0)); m.box('rust', (.21, .05, .42), (.12, 1.625, .38), rot=(9.6, 0, 0), mirror=True, bevel=.014); m.box('hot', (.48, .03, .06), (0, 1.590, .665), rot=(9.6, 0, 0)); m.box('iron', (.86, .38, .07), (0, 1.445, .800), rot=(-10, 0, 0), bevel=.02)
    # brass vats in iron cages
    x, y = 1.18, 1.46; m.cyl('cast', .44, .12, (x, y, .14), sides=18, bevel=.03, mirror=True); m.lathe('brass', [(.36, .22), (.38, .28), (.38, .84), (.34, .88)], (x, y, 0), sides=18, smooth=50, mirror=True); m.lathe('team', [(.40, .84), (.42, .88), (.40, .95), (.31, 1.06), (.18, 1.125)], (x, y, 0), sides=18, smooth=50, mirror=True); m.lathe('cast', [(.21, 1.07), (.21, 1.13), (.16, 1.16), (0, 1.17)], (x, y, 0), sides=12, smooth=40, mirror=True)
    turned(m, 'steel', [(.38, .81), (.45, .825), (.45, .895), (.38, .91)], (x, y, 0), sides=18, smooth=40, mirror=True); first = m.count(); m.box('iron', (.05, .09, .60), (x + .395, y, .54), bevel=.012, mirror=True); m.repeat(first, turns=(-32, 32, 90, 148, 212), about=(x, y, 0), last=first + 1)
    first = m.count(); m.cyl('glow', .12, .012, (x, y + .385, .56), axis='y', sides=10, mirror=True); turned(m, 'steel', [(.11, 0), (.16, .01), (.15, .05), (.11, .05)], sides=12, mirror=True, smooth=30, **Seat((x, y + .37, .56), (-90, 0, 0))()); m.box('iron', (.03, .03, .24), (x, y + .41, .56), mirror=True); last = m.count(); m.repeat(first, turns=(-60, 60), about=(x, y, 0), last=last)
    m.cyl('brass', .10, .08, (x, y, 1.15), sides=10, bevel=.02, mirror=True); m.tube('brass', [(x + .20, y, 1.02), (x + .22, y - .06, 1.20), (x + .42, y - .42, 1.22), (x + .44, y - .62, 1.0), (x + .30, y - .72, .92)], .06, sides=7, mirror=True, smooth=60)
    # coils behind
    x, y = 1.56, -1.80; m.box('iron', (.56, .50, .34), (x, y, .30), bevel=.024, mirror=True); m.lathe('cast', [(.15, .45), (.15, 2.34), (.08, 2.40), (.08, 2.92), (.17, 2.97), (.10, 3.05), (0, 3.06)], (x, y, 0), sides=12, smooth=40, mirror=True)
    first = m.count(); turned(m, 'brass', [(.13, .0), (.25, .055), (.25, .085), (.13, .14)], (x, y, .50), sides=10, smooth=50, mirror=True)
    for i in range(1, 11): m.repeat(first, (0, 0, .165 * i), last=first + 1)
    for z, r in ((2.46, .34), (2.76, .27)): turned(m, 'steel', [(r - .12, z - .01), (r - .02, z - .05), (r + .03, z), (r - .02, z + .05), (r - .12, z + .01)], (x, y, 0), sides=14, smooth=60, mirror=True)
    turned(m, 'hot', [(.07, 2.56), (.17, 2.56), (.17, 2.66), (.07, 2.66)], (x, y, 0), sides=10, smooth=40, mirror=True)
    for s in (-1, 1): m.mark('spark', (s * x, y, 3.06), aim=(0, 0, 1)); m.mark('smoke', (s * 1.0, .6, 1.5))
    m.mark('smoke', (0, -.6, 2.8)); m.mark('lamp', (0, 1.9, .6)); return m


def de_cannon():
    m = Machine('de_cannon', LARGE, 23)
    slab(m, 'cobble', cog(1.40, 16, .12), .15)
    # bunker
    block(m, 'dark', octagon(1.06), octagon(.92), .15, .76)
    for a in (0, 45, -45, 90, -90): slope(m, 'iron' if a % 90 else 'rust', along(a), (-.37, .37, 1.06, .15), (-.32, .32, .94, .70), .09, bevel=.022, **(dict(mirror=True) if abs(a) < 90 else {}))
    first = m.count(); f = along(22.5); m.hull('steel', [f(u, o, z) for u in (-.075, .075) for o, z in ((1.0, .15), (1.34, .15), (1.28, .34), (1.10, .84), (.9, .84))], mirror=True, bevel=.022); spike(m, f(0, 1.17, .60), .30, .075, (0, 70, 22.5), sides=6, mirror=True); last = m.count(); m.repeat(first, turns=(45, -45, -90), last=last)
    slab(m, 'iron', octagon(1.03), .83, .70, .951, bevel=.026)
    # riveted dome
    t = m.part('turret', 'turret', (0, 0, .84)); m.cyl('dark', .86, .05, (0, 0, .82), sides=26, part=t); z = .86; dome = [(.86, 0), (.90, .06), (.88, .22), (.78, .44), (.60, .62), (.36, .74), (.14, .785), (0, .79)]; m.lathe('cast', [(r, z + h) for r, h in dome], sides=26, smooth=60, part=t)
    turned(m, 'steel', [(.87, z + .02), (.955, z + .04), (.955, z + .15), (.87, z + .17)], sides=26, smooth=30, part=t); first = m.count(); m.bolts('metal', [(.955, 0, z + .095)], .028, up=(1, 0, 0), part=t, sym=False); around(m, first, 18)
    skin = [(.875, .22), (.78, .435), (.60, .62), (.37, .735)]; plate = [(r + .010, z + h - .01) for r, h in skin] + [(r + .048 * r / .9, z + h + .036) for r, h in skin[::-1]]
    turned(m, 'team', plate, start=-46, span=88, sides=8, part=t, mirror=True, bevel=.010)
    for a, mat, w in ((-56, 'steel', 7), (45, 'steel', 7), (55, 'iron', 33), (-88, 'iron', 29)): turned(m, mat, plate, start=a, span=w, sides=max(1, w // 9), part=t, mirror=True, bevel=.010)
    m.hull('iron', [(a, b, c) for w, b, c in ((.46, .40, .90), (.46, .98, .92), (.42, .36, 1.56), (.38, .74, 1.60), (.42, 1.0, 1.24)) for a in (-w, w)], part=t, bevel=.028); m.hull('steel', [(a, b, c) for w, b, c in ((.34, 1.0, 1.36), (.30, .765, 1.61), (.34, 1.04, 1.38), (.30, .80, 1.645), (.32, .46, 1.60), (.32, .46, 1.64)) for a in (-w, w)], part=t, bevel=.014)
    m.cyl('steel', .23, .12, (0, -.16, z + .755), sides=16, part=t, bevel=.02); m.cyl('iron', .17, .05, (0, -.16, z + .875), sides=14, part=t, bevel=.016); m.box('bare', (.07, .26, .03), (0, -.16, z + .935), part=t)
    for a in (30, 90, 150): m.box('hot', (.11, .02, .045), (.228 * math.cos(math.radians(a)), -.16 + .228 * math.sin(math.radians(a)), z + .83), rot=(0, 0, a - 90), part=t, sym=False)
    chimney(m, Seat((.30, -.60, z + .50), (8, 6, 0)), .11, .64, (.4,), part=t, mirror=True)
    # the fortress gun
    o = (0, .62, 1.24); g = m.part('gun', 'gun', o, t, (1, 0, 0), .34); m.cyl('cast', .33, .16, (0, .92, 1.24), axis='y', sides=20, bevel=.03, part=g)
    m.lathe('gun', [(.275, 0), (.275, .30), (.235, .36), (.225, .78), (.200, .84), (.190, 1.36), (.255, 1.42), (.270, 1.46), (.270, 1.58), (.225, 1.60), (.225, 1.66), (.270, 1.68), (.270, 1.80), (.245, 1.84), (.155, 1.84), (.148, 1.5), (0, 1.5)], (0, 1.06, 1.24), axis='y', sides=18, smooth=40, part=g)
    for y, r in ((1.20, .275), (1.62, .230), (2.10, .195)): turned(m, 'brass', [(r - .02, -.04), (r + .045, -.032), (r + .045, .032), (r - .02, .04)], sides=18, smooth=40, part=g, **Seat((0, y, 1.24), (-90, 0, 0))())
    m.cyl('bare', .050, .84, (.17, .98, 1.52), axis='y', sides=8, part=g, mirror=True); m.box('iron', (.52, .12, .14), (0, 1.72, 1.46), part=g, bevel=.02); m.mark('muzzle', (0, 2.92, 1.24), g)
    m.mark('smoke', (0, -.2, 1.7)); m.mark('smoke', (.7, .5, .9)); m.mark('lamp', (0, 1.6, .6)); return m


def de_furnace():
    m = Machine('de_furnace', LARGE, 24)
    slab(m, 'cobble', cog(2.0, 20, .15), .15); m.cyl('deck', 1.50, .05, (0, 0, .14), sides=28); m.cyl('embers', 1.10, .02, (0, 0, .185), sides=22, sym=False); turned(m, 'steel', [(1.08, .17), (1.20, .17), (1.17, .27), (1.10, .27)], sides=26, smooth=30)
    # cauldron
    c = (0, 0, 0); m.lathe('cast', [(0, .40), (.46, .42), (.86, .60), (1.12, .94), (1.20, 1.36), (1.17, 1.70), (1.28, 1.76), (1.28, 1.90), (1.08, 1.92), (1.05, 1.70)], c, sides=28, smooth=50); m.lathe('lava', [(1.07, 1.72), (.52, 1.775), (.48, 1.70)], c, sides=20, smooth=60, sym=False); m.lathe('melt', [(.52, 1.775), (.26, 1.790), (0, 1.795)], c, sides=20, smooth=60, sym=False)
    first, f = m.count(), along(22.5); m.hull('steel', [f(b, r, z) for b in (-.07, .07) for r, z in ((1.10, 1.02), (1.19, .98), (1.26, 1.36), (1.31, 1.72), (1.15, 1.72))], bevel=.018, sym=False); around(m, first, 8)
    turned(m, 'steel', [(1.17, 1.20), (1.26, 1.22), (1.26, 1.36), (1.18, 1.38)], sides=28, smooth=30); first = m.count(); m.bolts('metal', [(1.26, 0, 1.29)], .036, up=(1, 0, 0), sym=False); around(m, first, 20)
    first = m.count(); turned(m, 'team', [(1.17, 1.41), (1.235, 1.42), (1.215, 1.68), (1.15, 1.69)], start=26, span=38, sides=4, bevel=.010); around(m, first, 8)
    first = m.count(); s = wall(9, (1.075, .170, .93), -26); m.cyl('iron', .16, .07, sides=10, bevel=.018, sym=False, **s((0, 0, -.01))); m.cyl('hot', .11, .012, sides=8, sym=False, **s((0, 0, .065))); m.repeat(first, turns=[36 * i for i in range(1, 10)], last=m.count())
    # four claws hold it
    f = along(45); first = m.count(); side = lambda w, pts: [f(u, o, z) for u in (-w, w) for o, z in pts]
    m.hull('iron', side(.26, ((1.50, .15), (2.16, .15), (2.10, .42), (1.84, .62), (1.52, .62))), mirror=True, bevel=.03); m.hull('iron', side(.17, ((1.62, .50), (1.96, .50), (2.02, 1.40), (1.90, 1.96), (1.64, 1.90), (1.72, 1.36))), mirror=True, bevel=.03); m.hull('iron', side(.17, ((1.66, 1.84), (1.92, 1.92), (1.66, 2.40), (1.40, 2.46), (1.38, 2.20))), mirror=True, bevel=.03)
    m.hull('team', side(.27, ((1.96, 1.84), (1.68, 2.42), (2.02, 1.88), (1.73, 2.47))), mirror=True, bevel=.016); m.hull('team', side(.27, ((1.66, 2.42), (1.34, 2.49), (1.67, 2.48), (1.36, 2.55))), mirror=True, bevel=.016)
    m.hull('bare', [f(u, o, z) for w, o, z in ((.15, 1.44, 2.46), (.15, 1.40, 2.18), (.11, 1.18, 2.36), (.11, 1.24, 2.10), (.03, .98, 1.86), (.03, 1.02, 1.80)) for u in (-w, w)], mirror=True, bevel=.018); m.cyl('brass', .13, .46, f(-.23, 1.78, 1.88), axis='y', rot=(90, 0, 135), sides=12, bevel=.02, mirror=True); m.cyl('bare', .055, .80, f(0, 2.06, .56), rot=(0, 0, 0), sides=8, mirror=True)
    last = m.count(); m.repeat(first, rot=(0, 0, 180), last=last)
    # pumps at the sides with hoses
    x, y = 1.66, 0; m.box('iron', (.52, .74, .26), (x, y, .27), bevel=.026, mirror=True); m.lathe('brass', [(.20, .38), (.23, .42), (.23, 1.00), (.20, 1.06), (.10, 1.08), (0, 1.08)], (x, y, 0), sides=14, smooth=40, mirror=True)
    for z in (.52, .90): turned(m, 'iron', [(.21, z - .035), (.27, z - .028), (.27, z + .028), (.21, z + .035)], (x, y, 0), sides=14, smooth=40, mirror=True)
    p = m.part('pump', 'pump', (x, y, 1.1), axis=(0, 0, 1), value=.32); m.cyl('bare', .070, .52, (x, y, .72), sides=8, part=p, mirror=True); m.cyl('steel', .20, .12, (x, y, 1.22), sides=12, bevel=.022, part=p, mirror=True); m.cyl('team', .15, .03, (x, y, 1.335), sides=12, bevel=.008, part=p, mirror=True)
    m.tube('rubber', [(x, .20, .52), (x, .46, .60), (1.50, .56, .92), (1.22, .42, 1.06), (1.08, .36, 1.04)], .075, sides=8, mirror=True, smooth=60); m.tube('rubber', [(x, -.20, .52), (x, -.46, .60), (1.50, -.56, .92), (1.22, -.42, 1.06), (1.08, -.36, 1.04)], .075, sides=8, mirror=True, smooth=60)
    # chimneys at the back, spout in front
    m.box('iron', (1.44, .46, .60), (0, -1.68, .44), bevel=.03); chimney(m, Seat((.44, -1.68, .72)), .21, 2.68, (.16, .40, .64), mirror=True); m.tube('cast', [(0, -1.60, .60), (0, -1.40, 1.0), (0, -1.10, 1.06)], .16, sides=10, smooth=60)
    for s in (-1, 1): m.mark('chimney', (s * .44, -1.68, 3.4), aim=(0, 0, 1))
    m.hull('iron', [(a, b, c) for w, b, c in ((.24, 1.10, 1.52), (.24, 1.10, 1.86), (.16, 1.56, 1.66), (.16, 1.56, 1.84), (.18, 1.10, 1.40)) for a in (-w, w)], bevel=.022); m.box('glow', (.20, .52, .02), (0, 1.32, 1.855), rot=(-2, 0, 0)); m.box('steel', (.07, .50, .10), (.15, 1.33, 1.87), rot=(-2, 0, 0), mirror=True, bevel=.014)
    m.box('iron', (.86, .52, .20), (0, 1.56, .24), bevel=.024); m.box('glow', (.62, .30, .02), (0, 1.56, .345)); m.box('glow', (.13, .03, 1.42), (0, 1.555, 1.02))
    m.mark('smoke', (.9, .5, 1.8)); m.mark('smoke', (-1.4, -1.2, 2.2)); m.mark('lamp', (0, 2.0, 1.0)); m.mark('lamp', (0, 0, 2.6)); return m


MODELS = {
    'de_tank': (de_tank, 768), 'de_worker': (de_worker, 768), 'de_buggy': (de_buggy, 768), 'de_aa': (de_aa, 768), 'de_drill': (de_drill, 768),
    'de_hammer': (de_hammer, 768), 'de_walker': (de_walker, 768), 'de_bomber': (de_bomber, 768), 'de_airship': (de_airship, 768),
    'de_hq': (de_hq, 1024), 'de_power': (de_power, 1024), 'de_refinery': (de_refinery, 1024), 'de_barracks': (de_barracks, 1024), 'de_factory': (de_factory, 1024),
    'de_airpad': (de_airpad, 1024), 'de_radar': (de_radar, 1024), 'de_lab': (de_lab, 1024), 'de_furnace': (de_furnace, 1024),
    'de_turret': (de_turret, 512), 'de_aaturret': (de_aaturret, 512), 'de_cannon': (de_cannon, 768),
}


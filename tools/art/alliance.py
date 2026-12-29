"""Alliance: chamfered plates in blue-grey and white, cyan light, orange marks. Metres, x right, y forward, z up."""
from kit import *
from mathutils.bvhtree import BVHTree

PALETTE = {
    'paint': dict(colour='#6f8293', panel=(.78, .46), rough=.44, wear=.85, worn='#d3dade', dirt='#66533f', dust=.38),
    'deep': dict(colour='#4a5b6a', panel=(.62, .40), rough=.48, wear=.75, worn='#aeb9c0', dirt='#66533f', dust=.38),  # lower and inner armour
    'plate': dict(colour='#c3c8c6', panel=(.86, .55), rough=.44, wear=.70, worn='#58636c', dirt='#6e5a45', dust=.38),
    'sheet': dict(colour='#8b9ba8', rough=.40, wear=.55, worn='#d3dade', dirt='#66533f'),  # paint without joints: dishes, domes, round things
    'white': dict(colour='#d3d7d4', rough=.42, wear=.45, worn='#58636c', dirt='#6e5a45'),  # plate without joints
    'team': dict(colour='#d8d8d8', team=1., rough=.42, wear=.55, worn='#8d969c', dirt='#6e5a45', dust=.22),
    'field': dict(colour='#d8d8d8', team=1., rough=.55, wear=.45, worn='#6b7278', dirt='#6e5a45', dust=.10, dirty=.35),  # team colour painted on floors
    'mark': dict(colour='#d9dcd8', rough=.6, wear=.55, worn='#7d8488', dirt='#6e5a45', dust=.15, dirty=.5),  # white floor paint
    'dark': dict(colour='#2f373f', rough=.55, wear=.45, worn='#7b858d', metal=.3),
    'metal': dict(colour='#6d757c', rough=.34, wear=.5, worn='#c9ced2', metal=.9),
    'gun': dict(colour='#434c54', rough=.36, wear=.5, worn='#aab2b8', metal=.7),
    'rubber': dict(colour='#202326', rough=.85, wear=.0, dirt='#66533f'),
    'track': dict(colour='#2c2f32', rough=.62, wear=.5, worn='#80868b', metal=.6, dirt='#66533f'),
    'glass': dict(colour='#14364a', rough=.10, wear=.0, metal=.3, grain=.1, dust=.1),
    'glow': dict(colour='#63e4ff', glow=1., rough=.4, wear=.0, grain=0., dust=0.),
    'amber': dict(colour='#ffb347', glow=.8, rough=.4, wear=.0, grain=0., dust=0.),  # turning beacons
    'orange': dict(colour='#d97a1f', rough=.5, wear=.5, worn='#6c7780'),
    'ore': dict(colour='#eab03a', rough=.36, wear=.85, worn='#fff0b4', metal=.12, grain=.9, dust=0., dirt='#9a6417'),
    'concrete': dict(colour='#7f8080', panel=(1.25, 1.25), rough=.85, wear=.20, worn='#a9a9a6', dirt='#66533f', grain=.9, joint=.016),
    'floor': dict(colour='#474d52', panel=(.80, .80), rough=.80, wear=.30, worn='#8b9296', dirt='#66533f', grain=.8, joint=.014),  # dark steel floors, landing ground
    'sand': dict(colour='#a08a66', rough=.95, wear=.0, grain=1., dust=.0, dirt='#6e5a45'),
}


# ---- shapes

def rect(w, d, c=.05, corners=(1, 1, 1, 1), at=(0, 0)):
    """Outline of a rectangle with cut corners (front right, front left, back left, back right), counter-clockwise."""
    x, y = w / 2, d / 2; a, b, e, f = (c * q for q in corners); out = []
    for p in ((x, y - a), (x - a, y), (b - x, y), (-x, y - b), (-x, e - y), (e - x, -y), (x - f, -y), (x, f - y)):
        if not out or abs(p[0] - out[-1][0]) + abs(p[1] - out[-1][1]) > 1e-6: out.append(p)
    return [(p[0] + at[0], p[1] + at[1]) for p in out]


def ring(r, sides=8, turn=.5):
    return [(r * math.cos(2 * math.pi * (i + turn) / sides), r * math.sin(2 * math.pi * (i + turn) / sides)) for i in range(sides)]


def inset(outline, d):
    """The outline drawn in by d on every side."""
    n, out = len(outline), []
    for i in range(n):
        a, b, c = (V(outline[(i + k) % n]).to_2d() for k in (-1, 0, 1)); u, w = (b - a).normalized(), (c - b).normalized(); p, q = V((-u.y, u.x)), V((-w.y, w.x))
        out.append(tuple(b + (p + q) * (d / max(1 + p.dot(q), .3))))
    return out


def panel(m, material, start, u, v, outline, thick, edge=0., **k):
    """A plate on any plane: its outline (along u, along v) is measured from the point `start`; it rises by `thick` along u x v. `edge` draws the upper face in."""
    if sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(outline, outline[1:] + outline[:1])) < 0: outline = outline[::-1]
    o, u, v = V(start), V(u).normalized(), V(v).normalized(); w = u.cross(v).normalized(); n = len(outline); top = inset(outline, edge) if edge else outline
    verts = [o + u * a + v * b for a, b in outline] + [o + u * a + v * b + w * thick for a, b in top]
    return m.mesh(material, verts, [list(range(n))[::-1], list(range(n, 2 * n))] + [[i, (i + 1) % n, (i + 1) % n + n, i + n] for i in range(n)], **k)


def clad(m, material, turn, low, high, half, thick, cut=0., shift=0., corners=(1, 1, 1, 1), half2=None, edge=0., **k):
    """An armour plate on a wall or slope that faces `turn` degrees (0 right, 90 front), from low (outwards, z) to high; half2 = half width at the top; shift moves it to the left as seen from outside."""
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn)); a, b = (V((c * o, s * o, z)) for o, z in (low, high)); long = (b - a).length
    outline = rect(2 * half, long, cut, corners, (0, long / 2)); q = 1 if half2 is None else half2 / half
    return panel(m, material, a, (-s, c, 0), b - a, [(x * (1 + (q - 1) * y / long) + shift, y) for x, y in outline], thick, edge, **k)


def wall(m, material, a, b, low, high, thick, cut=0., lean=0., corners=(1, 1, 1, 1), **k):
    """An upright plate over the line a -> b of the plan, thick to the right of that way; `lean` tips its top to the left."""
    u = V((*b, 0)) - V((*a, 0)); v = V((0, 0, high - low)) - V((u.y, -u.x, 0)).normalized() * lean
    return panel(m, material, (*a, low), u, v, rect(u.length, v.length, cut, corners, (u.length / 2, v.length / 2)), thick, **k)


def bar(m, material, a, b, w, h=None, up=(0, 0, 1), end=1., **k):
    """A square beam from a to b, w wide, h high along `up`; `end` scales the far end."""
    a, b = V(a), V(b); d = (b - a).normalized(); s = d.cross(V(up)).normalized(); t = s.cross(d); h = h or w
    verts = [p + s * (i * w / 2 * q) + t * (j * h / 2 * q) for p, q in ((a, 1), (b, end)) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    return m.mesh(material, verts, [[3, 2, 1, 0], [4, 5, 6, 7]] + [[i, (i + 1) % 4, (i + 1) % 4 + 4, i + 4] for i in range(4)], **k)


def piston(m, a, b, r=.03, share=.55, sleeve='dark', rod='metal', **k):
    """A hydraulic cylinder: a thick sleeve at a, a bright rod to b."""
    a, b = V(a), V(b); c = a.lerp(b, share); m.tube(sleeve, [a, c], r, sides=8, **k); m.tube(rod, [c, b], r * .55, sides=6, **k)


def around(m, first, angles, axis=(0, 0, 1), about=(0, 0, 0)):
    """Copies what was made since `first` around any axis through a point."""
    last = m.count(); axis = V(axis).normalized()
    for a in angles: m.repeat(first, rot=[math.degrees(q) for q in Matrix.Rotation(math.radians(a), 3, axis).to_euler()], about=about, last=last)


# ---- things

def strip(m, at, size, rot=(0, 0, 0), glow='glow', frame=.03, **k):
    """A light strip in a dark frame; it shines from its upper side."""
    x, y, z = size; up = Euler([math.radians(a) for a in rot]).to_matrix() @ V((0, 0, z * .5))
    m.box('dark', (x + frame, y + frame, z), at, rot=rot, **k); m.box(glow, (x, y, z * .4), V(at) + up, rot=rot, **k)


def tyre(m, at, r, w, kind='wheel', lugs=11, rim='white', part_of=0, part=None, rot=(0, 0, 0), mirror=True, hub='orange'):
    """An off-road tyre with two rows of lugs on a deep rim. Makes its own part on both sides, or goes into `part`."""
    p = m.part(kind, kind, at, part_of, (1, 0, 0), r) if part is None else part; k = dict(part=p, at=at, rot=rot, mirror=mirror, sym=False); h = w / 2; n = lugs * 4
    def gear(x, high, low, shift): return [(x, q * math.cos(a), q * math.sin(a)) for i in range(lugs) for t, q in ((.02, low), (.12, high), (.52, high), (.62, low)) for a in [2 * math.pi * (i + t + shift) / lugs]]
    for side, shift in ((1, 0.), (-1, .5)):
        rows = [gear(0, r, r * .86, shift), gear(side * h * .60, r, r * .86, shift), gear(side * h, r * .90, r * .82, shift)] + [gear(h * .90, r * .62, r * .62, shift)] * (side > 0)
        m.mesh('rubber', [v for q in rows for v in q], [[a * n + i, a * n + (i + 1) % n, (a + 1) * n + (i + 1) % n, (a + 1) * n + i][::side] for a in range(len(rows) - 1) for i in range(n)], smooth=20, **k)
    m.lathe(rim, [(r * .65, h * .84), (r * .63, h * 1.03), (r * .53, h * 1.03), (r * .47, h * .50), (0, h * .50)], axis='x', sides=12, smooth=25, **k)
    star = [(q * r * math.cos(a), q * r * math.sin(a)) for i in range(5) for t, q in ((-.17, .50), (.17, .50), (.5, .20)) for a in [2 * math.pi * (i + t) / 5]]; c = len(star)
    m.mesh('dark', [(x, *q) for x in (h * .50, h * .82) for q in star], [list(range(c, 2 * c))] + [[i, (i + 1) % c, (i + 1) % c + c, i + c] for i in range(c)], smooth=20, **k)
    m.lathe(hub, [(r * .17, h * .80), (r * .15, h * 1.0), (0, h * 1.0)], axis='x', sides=8, smooth=25, **k); return p


def tyres(m, x, places, r, w, **k):
    """A row of equal wheels on both sides that share their texture; places = [(y, kind)]."""
    first = m.count(); y0, kind = places[0]; tyre(m, (x, y0, r), r, w, kind, **k); last = m.count()
    for y, kind in places[1:]: m.repeat(first, (0, y - y0, 0), m.part(kind, kind, (x, y, r), 0, (1, 0, 0), r), last=last)


def hoop(m, material, profile, at=(0, 0, 0), sides=20, **k):
    """A closed ring: the outline (radius, height) turned around z, with a hole in the middle."""
    n = len(profile); verts = [(r * math.cos(2 * math.pi * (i + .5) / sides), r * math.sin(2 * math.pi * (i + .5) / sides), h) for i in range(sides) for r, h in profile]
    return m.mesh(material, verts, [[i * n + j, i * n + (j + 1) % n, (i + 1) % sides * n + (j + 1) % n, (i + 1) % sides * n + j] for i in range(sides) for j in range(n)], at=at, **k)


def shell(m, material, profile, a0, a1, thick=.05, steps=3, **k):
    """A curved plate: the outline (radius, height), from below to above, turned from a0 to a1 degrees around z; `thick` inwards (outwards if negative)."""
    p = [V(q) for q in profile]; back = []
    for i, q in enumerate(p): t = (p[min(i + 1, len(p) - 1)] - p[max(i - 1, 0)]).normalized(); back.append(q + V((-t.y, t.x)) * thick)
    turn = [math.radians(a0 + (a1 - a0) * i / steps) for i in range(steps + 1)]; return m.loft(material, [[(q.x * math.cos(a), q.x * math.sin(a), q.y) for q in p + back[::-1]] for a in turn], **k)


def lump(m, material, at, r, flat=.8, **k):
    """A rough boulder."""
    q = m.random; pts = []
    for i in range(11):
        z = 1 - 2 * (i + .5) / 11; a = i * 2.4 + q.uniform(-.4, .4); s = math.sqrt(1 - z * z); g = r * q.uniform(.82, 1.12); pts.append(V(at) + V((math.cos(a) * s * g, math.sin(a) * s * g, z * g * flat)))
    m.hull(material, pts, smooth=12, sym=False, **k)


def fan(m, at, r, part=0, blades=5, speed=1.2, rim='paint', high=.07, mirror=False, floor='dark', blade='metal'):
    """A round vent with turning blades."""
    k = dict(at=at, mirror=mirror, sym=False); hoop(m, rim, [(r * 1.24, -.01), (r * 1.20, high * .75), (r * 1.10, high), (r * 1.0, high), (r * .95, -.01)], part=part, sides=16, smooth=30, **k); m.lathe(floor, [(r * .97, high * .15), (0, high * .15)], sides=16, part=part, **k)
    p = m.part('fan', 'spin', V(at) + V((0, 0, high * .6)), part, value=speed); first = m.count(); at = V(at) + V((0, 0, high * .62)); m.box(blade, (r * .74, r * .30, .010), at + V((r * .53, 0, 0)), rot=(24, 0, 0), part=p, mirror=mirror, sym=False)
    m.repeat(first, about=at, turns=[360 * i / blades for i in range(1, blades)]); m.cyl('gun', r * .22, high * .4, at - V((0, 0, high * .2)), sides=8, part=p, mirror=mirror, sym=False, bevel=.006); return p


def scanner(m, at, part, wide=.27, high=.17, speed=.5, **k):
    """A turning radar antenna: a curved plate on a small arm. Makes its own part."""
    r = m.part('radar', 'spin', at, part, value=speed); x0, y0, z0 = at; n = 7; arc = [(wide * (2 * i / (n - 1) - 1)) for i in range(n)]
    for mat, h0, h1, back in (('white', 0, 1, 0), ('dark', .22, .40, .006), ('dark', .60, .78, .006)):
        skin = lambda d: [(x0 + x, y0 + d - .34 * wide + .37 * x * x / wide, z0 + (h - .5) * high * (1 - .34 * abs(x / wide) ** 2)) for h in (h0, h1) for x in arc]; q = 2 * n
        m.mesh(mat, skin(-.012) + skin(.012 + back), [[i, i + 1, n + i + 1, n + i] for i in range(n - 1)] + [[q + i, q + n + i, q + n + i + 1, q + i + 1] for i in range(n - 1)] + [[0, n, q + n, q], [n - 1, q + n - 1, q + 2 * n - 1, 2 * n - 1]] + [[a + i, q + a + i, q + a + i + 1, a + i + 1] for a in (0, n) for i in range(n - 1)], part=r, smooth=50, **k)
    m.box('dark', (wide * .22, wide * .55, high * .30), (x0, y0, z0), part=r, bevel=.006, **k); m.box('glow', (wide * .18, .02, high * .22), (x0, y0 + wide * .30, z0), part=r, **k); return r


def lamp(m, at, size=(.07, .03, .05), part=0, **k):
    m.box("glow", size, at, part=part, mirror=True, **k)


def antenna(m, at, height=.7, part=0):
    m.cyl('dark', .028, .06, at, sides=8, part=part); m.cyl('dark', .009, height, at, r2=.004, sides=5, part=part)


def hatch(m, at, r=.13, part=0, **k):
    m.cyl('paint', r, .05, at, sides=12, bevel=.012, part=part, **k); m.cyl('dark', r * .55, .025, V(at) + V((0, 0, .05)), sides=10, bevel=.006, part=part, **k)
    m.box('metal', (r * .3, r * .9, .02), V(at) + V((r * .8, 0, .05)), part=part, bevel=.004, **k)


def periscopes(m, at, r, part, count=5, start=20, span=140):
    for i in range(count):
        a = math.radians(start + span * i / (count - 1)); p = V(at) + V((math.cos(a) * r, math.sin(a) * r, 0)); m.box('dark', (.05, .03, .035), p, rot=(0, 0, math.degrees(a) - 90), part=part, sym=False, bevel=.004)


def rail(m, path, r=.008, part=0, **k):
    m.tube('metal', path, r, sides=5, part=part, **k)


def chevron(m, material, at, size=.3, wide=.07, turn=0., thick=.010, part=0, **k):
    """An arrow painted on the floor; it points along +y before `turn`."""
    c, d = math.cos(math.radians(turn)), math.sin(math.radians(turn)); q = size * .62
    m.plate(material, [(V(at).x + x * c - y * d, V(at).y + x * d + y * c) for x, y in ((size, -q), (size, -q + wide * 1.3), (0, wide * 1.3), (-size, -q + wide * 1.3), (-size, -q), (0, 0))], V(at).z, V(at).z + thick, part=part, **k)


def crate(m, at, size, material='plate', turn=0., part=0, **k):
    """A chest with two straps; `at` is the middle of its foot."""
    x, y, z = size; c = V(at) + V((0, 0, z / 2)); k = dict(rot=(0, 0, turn), part=part, **k); m.box(material, size, c, bevel=min(.014, z * .12), **k); q = Matrix.Rotation(math.radians(turn), 3, 'Z')
    for s in (-.27, .27): m.box('dark', (x * .10, y + .012, z + .012), c + q @ V((s * x, 0, 0)), **k)


# ---- buildings

def octagon(r, c=.414):
    return [(r, r * c), (r * c, r), (-r * c, r), (-r, r * c), (-r, -r * c), (-r * c, -r), (r * c, -r), (r, -r * c)]


def facing(degrees):
    """Coordinates of a wall that faces `degrees` (0 = right, 90 = front): along the wall, outwards, up."""
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees)); return lambda u, o, z: (o * c - u * s, o * s + u * c, z)


def slab(f, u, low, high, thick, u2=None):
    """Corners of a leaning plate on a wall: half width u, (outwards, z) at the bottom and at the top."""
    u2 = u if u2 is None else u2; return [f(a * w, o + t, z) for w, (o, z) in ((u, low), (u2, high)) for a in (-1, 1) for t in (0, thick)]


def base(m, x, y, cut, h=.14, way=None, even=True):
    """The foundation of every building: a concrete slab with cut corners and an armoured corner stone with a light on each cut. way = (x0, x1, y0): a drive at ground level, cut into the front edge as far as y0, so that vehicles stand on it with their wheels at z = 0. even=False when the two sides of the house differ: a mirrored slab would show the shade of one side on the other."""
    line = rect(2 * x, 2 * y, cut); d = cut * .7071
    if way: x0, x1, y0 = way; line[2:2] = [(x1, y), (x1, y0), (x0, y0), (x0, y)]; m.plate('floor', [(x0 - .02, y0 - .02), (x1 + .02, y0 - .02), (x1 + .02, y - .03), (x0 - .02, y - .03)], -.02, .025)
    m.plate('concrete', line, 0, h, 0 if way else .05, bevel=.03 if way else .018, sym=even and (not way or abs(way[0] + way[1]) < 1e-6))
    for s in (1, -1):
        a = 45 * s; at = V((x - cut / 2, s * (y - cut / 2), 0)) - V((1, s, 0)).normalized() * .13
        m.box('paint', (.16, d * 1.1, .12), at + V((0, 0, h + .03)), taper=(.03, .03), rot=(0, 0, a), mirror=True, bevel=.018); m.box('dark', (.07, d * .62, .02), at + V((0, 0, h + .092)), rot=(0, 0, a), mirror=True); m.box('glow', (.035, d * .5, .02), at + V((0, 0, h + .098)), rot=(0, 0, a), mirror=True)


def bastion(m, r=.78, high=.40, mats=('plate', 'paint')):
    """The low octagonal foot of the defence turrets: leaning plates around a dark core; the ring on top carries the turret."""
    m.plate('concrete', ring(r * 1.082), 0, .10, .03, bevel=.014); m.plate('dark', ring(r * .92), .09, high - .02, r * .22)
    for i, a in enumerate((90, 45, 0, -45, -90)):
        clad(m, mats[i % 2], a, (r * .90, .09), (r * .68, high - .03), r * .335, .05, .05, half2=r * .255, bevel=.014, mirror=abs(a) < 90)
        if i % 2: clad(m, 'glow', a, (r * .955, .165), (r * .925, .20), r * .17, .02, mirror=True)
        else: m.bolts('metal', [facing(a)(u * r * .24, r * .885, .19) for u in (-1, 1)], .020, up=facing(a)(0, .8, .6), mirror=abs(a) < 90)
    m.plate('deep', ring(r * .70), high - .05, high, .02, bevel=.012); m.cyl('dark', r * .56, .05, (0, 0, high - .01), sides=20, bevel=.012)


# ---- the last step

def done(m, low=22):
    """Last step of every model: drops the triangles that no camera above can see, so that the rest gets more texture; prints the size, how much of the picture each material takes and surfaces that would flicker because they lie in one plane."""
    tilting = ('gun', 'wheel', 'steer', 'leg', 'shin', 'foot', 'sway', 'lid')
    def tilts(i):
        while i > 0:
            p = m.parts[i]
            if p['kind'] in tilting or p['kind'] in ('spin', 'float') and abs(V(p['axis']).normalized().z) < .99: return True
            i = p['parent']
        return False
    data = []
    for s in m.solids:
        me = s['mesh']; co = np.empty(len(me.vertices) * 3); me.vertices.foreach_get('co', co); data.append((co.reshape(-1, 3), np.array([p.vertices[:] for p in me.polygons]).reshape(-1, 3)))
    seen = [np.zeros(len(t), bool) for _, t in data]
    def tree(ids):
        verts, tris, owner, start = [], [], [], 0
        for i in ids:
            for flip in (1, -1)[:1 + bool(m.solids[i]['half'])]: verts.append(data[i][0] * [flip, 1, 1]); tris.append(data[i][1][:, ::flip] + start); owner += [(i, t) for t in range(len(data[i][1]))]; start += len(data[i][0])
        verts = np.vstack(verts); return BVHTree.FromPolygons(verts.tolist(), np.vstack(tris).tolist(), all_triangles=True), owner, verts
    def look(way): return V((math.cos(math.radians(way[1])) * math.cos(math.radians(way[0])), math.sin(math.radians(way[1])) * math.cos(math.radians(way[0])), math.sin(math.radians(way[0]))))
    def picture(t, verts, d, steps):
        """What a camera far away in direction d hits first, on a grid of rays."""
        u = d.orthogonal().normalized(); w = d.cross(u); a, b = verts @ np.array(u), verts @ np.array(w); step = max(np.ptp(a), np.ptp(b)) / steps
        for p in np.arange(a.min() + step * .37, a.max(), step):
            for q in np.arange(b.min() + step * .41, b.max(), step):
                hit = t.ray_cast(u * p + w * q + d * 30, -d)
                if hit[2] is not None: yield hit
    ways = [(e, a + e) for e in (low, 40, 56, 72, 88) for a in range(0, 360, 30)]
    for i in range(len(m.parts)):
        ids = [k for k, s in enumerate(m.solids) if s['part'] == i]
        if not ids: continue
        t, owner, verts = tree(ids); dirs = [look(w) for w in ways + ([(-e, a) for e, a in ways] if tilts(i) else [])]
        for d in dirs[::2]:
            for hit in picture(t, verts, d, 150 if i == 0 else 60): k, f = owner[hit[2]]; seen[k][f] = True
        for k in ids:
            co, tri = data[k]
            for f in np.where(~seen[k])[0]:
                a, b, c = (V(co[q]) for q in tri[f]); n = (b - a).cross(c - a); size = n.length / 2
                if size < 1e-9: continue
                n.normalize(); front = [d for d in dirs if d.dot(n) > .03]
                for j in range(min(30, 4 + int(size / .001))):
                    p, q = (j * .7549 + .33) % 1, (j * .5698 + .33) % 1
                    if p + q > 1: p, q = 1 - p, 1 - q
                    at = a + (b - a) * p + (c - a) * q + n * 1e-3
                    if any(t.ray_cast(at, d)[2] is None for d in front): seen[k][f] = True; break
    groups = {}
    for k, s in enumerate(m.solids): groups.setdefault(k if s['twin'] is None else s['twin'], []).append(k)
    gone = 0
    for ids in groups.values():
        keep = np.any([seen[k] for k in ids], 0)
        if m.solids[ids[0]]['flag'] or keep.all(): continue
        for k in ids:
            bm = bmesh.new(); bm.from_mesh(m.solids[k]['mesh']); bm.faces.ensure_lookup_table(); bmesh.ops.delete(bm, geom=[bm.faces[f] for f in np.where(~keep)[0]], context='FACES'); bm.to_mesh(m.solids[k]['mesh']); bm.free(); gone += int((~keep).sum()) * (1 + bool(m.solids[k]['half']))
    left = [k for k, s in enumerate(m.solids) if len(s['mesh'].polygons)]; place = {k: n for n, k in enumerate(left)}
    t, owner, verts = tree(range(len(m.solids))); share, doubled = {}, {}; count = 0; name = lambda hit: m.names[m.solids[owner[hit[2]][0]]['material']]
    for a in range(0, 360, 45):
        d = look((55, a + 20))
        for hit in picture(t, verts, d, 110):
            share[name(hit)] = share.get(name(hit), 0) + 1; count += 1; under = t.ray_cast(hit[0] - d * 2e-5, -d)
            if under[2] is not None and under[3] < 6e-4 and under[1].dot(hit[1]) > .995 and hit[1].dot(d) > .15: doubled.setdefault((name(hit), name(under)), []).append(hit[0])
    for pair, places in doubled.items():
        if len(places) > 4: print(f"KIT {m.name}: {pair[0]} and {pair[1]} lie in one plane at {', '.join('(%.2f %.2f %.2f)' % tuple(p) for p in places[::max(1, len(places) // 3)][:3])}")
    m.solids = [{**m.solids[k], 'twin': None if m.solids[k]['twin'] is None else place[m.solids[k]['twin']]} for k in left]; lo, hi = verts.min(0), verts.max(0)
    print(f"KIT {m.name}: x {lo[0]:.2f}..{hi[0]:.2f}  y {lo[1]:.2f}..{hi[1]:.2f}  z {lo[2]:.2f}..{hi[2]:.2f}, {gone} hidden triangles dropped; from above: " + ' '.join(f'{k} {100 * v / count:.0f}' for k, v in sorted(share.items(), key=lambda q: -q[1]))); return m


# ---- units

def al_tank():
    m = Model('al_tank', PALETTE, 3)
    m.tracks(.66, .36, [(y, .19) for y in (-.62, -.31, 0, .31, .62)], .165, idler=[(-.98, .34, .14), (.98, .36, .14)], top=.54)
    # hull
    m.prism('dark', [(-1.02, .30), (-.90, .17), (.86, .17), (1.10, .36), (1.10, .52), (-1.08, .52)], .46)
    m.prism('paint', [(-1.12, .52), (-1.12, .66), (-1.02, .74), (.40, .74), (1.14, .55), (1.18, .48)], .47, taper=.02, bevel=.014)
    m.prism('plate', [(.42, .745), (.52, .765), (1.10, .60), (1.12, .565)], .30, bevel=.008)
    m.prism('team', [(.62, .757), (.66, .764), (.94, .688), (.96, .668)], .165, bevel=.006)
    m.box('dark', (.60, .02, .05), (0, 1.155, .50), rot=(-14, 0, 0)); m.box('metal', (.05, .05, .07), (.20, 1.18, .42), mirror=True, bevel=.01)
    # armour over the tracks, in blocks
    for y0, y1, mat in ((-1.12, -.60, 'paint'), (-.575, .02, 'plate'), (.045, .58, 'paint')):
        m.hull(mat, [(x, y, z) for y in (y0, y1) for x, z in ((.47, .52), (.47, .70), (.76, .70), (.89, .57), (.89, .36), (.84, .34))], mirror=True, bevel=.011)
    m.hull('team', [(.47, .605, .52), (.47, .605, .70), (.76, .605, .70), (.89, .605, .57), (.89, .605, .36), (.84, .605, .34), (.47, 1.24, .46), (.47, 1.16, .56), (.74, 1.16, .56), (.84, 1.20, .47), (.84, 1.22, .38)], mirror=True, bevel=.011)
    m.box('team', (.022, .46, .15), (.893, -.277, .47), mirror=True, bevel=.005)
    for y in (.98, .90): m.box('white', (.11, .035, .012), (.64, y, .628 + (.98 - y) * .25), rot=(-14, 0, 0), mirror=True)
    for y in (-1.06, -.86, -.66, -.51, -.28, -.05, .11, .31, .52): m.bolts('metal', [(.838, y, .642)], .014, up=(.7, 0, .75), mirror=True)
    m.box('dark', (.20, .05, .05), (.655, 1.165, .515), mirror=True, bevel=.006); lamp(m, (.62, 1.192, .515), (.075, .02, .035)); lamp(m, (.71, 1.192, .515), (.075, .02, .035)); lamp(m, (.80, -1.125, .60), (.09, .02, .035))
    # stowage on the fenders, tow cable, tools
    for y in (-.98, -.78): m.box('plate', (.21, .17, .10), (.62, y, .75), bevel=.010, mirror=True); m.box('dark', (.215, .022, .104), (.62, y, .75), mirror=True)
    rail(m, [(.50, -.44, .715), (.53, -.30, .73), (.53, .30, .73), (.49, .44, .715)], .016, mirror=True); m.box('metal', (.05, .30, .022), (.72, -.27, .712), mirror=True, bevel=.005)
    # engine deck
    m.box('dark', (.80, .44, .02), (0, -.82, .745)); m.slats('metal', (.31, .36, .03), (.215, -.82, .765), 7, frame='dark', mirror=True)
    m.box('paint', (.08, .46, .045), (0, -.82, .765), bevel=.008); m.box('paint', (.80, .035, .045), (0, -.60, .765), bevel=.008); m.box('paint', (.80, .035, .045), (0, -1.035, .765), bevel=.008)
    m.box('plate', (.86, .09, .13), (0, -1.155, .62), bevel=.012); m.cyl('metal', .052, .17, (.30, -1.11, .72), axis='y', rot=(62, 0, 0), sides=10, mirror=True, bevel=.01); m.mark('exhaust', (.30, -1.22, .82), aim=(0, -.6, .8))
    m.box('orange', (.10, .02, .05), (.28, -1.205, .60), mirror=True); m.cyl('deep', .062, .62, (-.31, -1.02, .82), axis='x', sides=10, bevel=.012)
    for x in (.12, .24): m.box('dark', (.03, .13, .13), (x, -1.02, .82), mirror=True, bevel=.006)
    for i in range(3): m.box('track', (.17, .085, .035), (.375, .98 - i * .095, .662 + i * .0225), rot=(-14, 0, 0), mirror=True, bevel=.008)
    # turret
    t = m.part('turret', 'turret', (0, -.06, .74)); m.cyl('dark', .43, .06, (0, -.06, .73), sides=20, part=t)
    body = [(.44, .20), (.52, -.05), (.50, -.38), (.34, -.62)]
    m.hull('paint', [(s * x, y, .80) for s in (-1, 1) for x, y in body] + [(s * x, y, .92) for s in (-1, 1) for x, y in ((.47, .24), (.56, -.06), (.54, -.40), (.38, -.68))] + [(s * x, y, 1.12) for s in (-1, 1) for x, y in ((.24, .06), (.34, -.12), (.33, -.40), (.26, -.56))] + [(s * .20, .44, .84) for s in (-1, 1)] + [(s * .20, .38, .98) for s in (-1, 1)], part=t, bevel=.013, sym=True)
    # cheek plates
    m.hull('plate', [(.25, .47, .82), (.25, .40, 1.03), (.31, .10, 1.10), (.33, .12, 1.125), (.29, .43, 1.045), (.29, .515, .82), (.52, .27, .82), (.50, .22, .98), (.55, .26, .98), (.565, .31, .82), (.595, -.02, .93), (.56, -.02, 1.0)], part=t, mirror=True, bevel=.008)
    m.hull('plate', [(.362, -.135, 1.105), (.350, -.385, 1.105), (.552, -.095, .950), (.535, -.395, .950), (.378, -.135, 1.130), (.366, -.385, 1.130), (.578, -.095, .966), (.560, -.395, .966)], part=t, mirror=True, bevel=.006); m.box('dark', (.06, .15, .012), (.467, -.25, 1.055), rot=(0, 39, 0), part=t, mirror=True)
    for i in range(3): m.cyl('gun', .024, .10, (.50 + i * .028, .115 - i * .065, 1.00 - i * .012), axis='y', rot=(-52, 0, -38), sides=7, part=t, mirror=True)
    # rack on the back of the turret
    m.box('dark', (.62, .24, .10), (0, -.735, .93), part=t, bevel=.012); rail(m, [(.31, -.62, 1.04), (.32, -.85, 1.04), (0, -.86, 1.04)], .010, t, mirror=True)
    for x, w, h in ((.17, .24, .13), (-.05, .16, .10), (-.21, .13, .15)): m.box('plate' if w > .2 else 'paint', (w, .19, h), (x, -.745, .98 + h / 2), part=t, bevel=.010, sym=False); m.box('dark', (.02, .195, h + .004), (x, -.745, .98 + h / 2), part=t, sym=False)
    m.plate('team', [(.10, .085), (.225, .055), (.322, -.125), (.314, -.395), (.245, -.548), (-.245, -.548), (-.314, -.395), (-.322, -.125), (-.225, .055), (-.10, .085)], 1.112, 1.136, part=t, bevel=.006)
    hatch(m, (.17, -.28, 1.13), .115, t); periscopes(m, (.17, -.28, 1.145), .145, t); hatch(m, (-.18, -.36, 1.13), .090, t)
    m.box('dark', (.16, .20, .11), (-.17, -.06, 1.16), part=t, bevel=.012); m.box('glass', (.12, .02, .065), (-.17, .046, 1.17), part=t); m.box('glow', (.05, .02, .016), (-.17, .046, 1.118), part=t)
    m.box('metal', (.045, .30, .03), (.055, -.42, 1.13), part=t, bevel=.004); antenna(m, (.33, -.60, 1.06), .62, t); antenna(m, (-.35, -.60, 1.04), .40, t)
    # gun
    g = m.part("gun", "gun", (0, .30, .94), t, (1, 0, 0), .16); m.box('dark', (.35, .24, .23), (0, .42, .94), part=g, bevel=.020); m.box('paint', (.22, .20, .25), (0, .54, .94), part=g, bevel=.016, taper=(.03, .02))
    m.lathe('gun', [(.090, 0), (.100, .015), (.100, .34), (.076, .37), (.076, .60), (.086, .61), (.086, .70), (.072, .71), (.069, .93), (.100, .95), (.106, 1.00), (.106, 1.12), (.088, 1.15), (.058, 1.15), (.055, 1.03)], (0, .60, .94), axis='y', sides=12, part=g)
    m.box('dark', (.234, .07, .042), (0, 1.655, .94), part=g); m.cyl('orange', .090, .035, (0, 1.255, .94), axis='y', sides=12, part=g, bevel=.005)
    m.cyl('dark', .03, .34, (.15, .50, .985), axis='y', sides=8, part=g); m.mark('muzzle', (0, 1.76, .94), g)
    m.mark('smoke', (0, -.8, .8)); return done(m)


def al_scout():
    m = Model('al_scout', PALETTE, 7); R, W = .29, .25
    # wheels on long arms with orange springs
    tyres(m, .555, ((.60, 'steer'), (-.60, 'wheel')), R, W)
    for y in (.60, -.60):
        m.hull('dark', [(.18, y + s * .17, z) for s in (-1, 1) for z in (.29, .33)] + [(.46, y + s * .05, z) for s in (-1, 1) for z in (.26, .31)], mirror=True)
        piston(m, (.25, y - .04, .58), (.43, y, .34), .038, sleeve='orange', mirror=True)
    # tub, nose and hood
    m.prism('dark', [(-.86, .34), (-.70, .22), (.58, .22), (.94, .34), (.94, .42), (.30, .52), (-.86, .52)], .215)
    m.hull('paint', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.235, .27, .32), (.235, .27, .60), (.235, .58, .565), (.165, .98, .42), (.15, .97, .30), (.20, .60, .24))], bevel=.014)
    panel(m, 'plate', (0, .965, .428), (-1, 0, 0), (0, -.385, .145), [(-.11, .02), (.11, .02), (.175, .34), (.12, .39), (-.12, .39), (-.175, .34)], .022, .006)
    m.slats('metal', (.24, .18, .03), (0, .44, .595), 4, frame='dark')
    m.box('dark', (.50, .07, .09), (0, .985, .345), bevel=.014); m.tube('metal', [(.20, 1.0, .33), (.20, 1.035, .50), (0, 1.035, .50)], .022, sides=6, mirror=True)
    m.box('dark', (.11, .06, .075), (.112, .975, .455), mirror=True, bevel=.008); m.box('glow', (.085, .02, .05), (.112, 1.005, .455), mirror=True)
    # mudguards
    for y, mat in ((.60, 'team'), (-.60, 'paint')):
        m.prism(mat, [(y + a, z) for a, z in ((.32, .43), (.21, .615), (-.21, .635), (-.33, .47), (-.305, .455), (-.195, .605), (.195, .587), (.298, .42))], .125, x=.375, mirror=True, bevel=.008)
    m.box('dark', (.10, .24, .012), (.375, .60, .637), rot=(-3, 0, 0), mirror=True, bevel=.004); m.box('plate', (.21, .045, .02), (.375, .845, .562), rot=(-59, 0, 0), mirror=True, bevel=.005)
    for y in (-.86, -.80): m.box('orange', (.17, .030, .012), (.375, y, .612 + (y + .86) * .35), rot=(25, 0, 0), mirror=True)
    # flanks between the wheels
    m.hull('paint', [(x, y, z) for y in (-.25, .25) for x, z in ((.22, .24), (.37, .24), (.46, .34), (.43, .50), (.22, .53))], mirror=True, bevel=.014)
    clad(m, 'team', 0, (.425, .503), (.235, .530), .20, .018, .04, mirror=True, bevel=.004); m.box('dark', (.04, .30, .07), (.445, 0, .38), rot=(0, 10, 0), mirror=True, bevel=.006); m.box('glow', (.02, .16, .022), (.467, 0, .385), rot=(0, 10, 0), mirror=True)
    # open cab
    m.box('deep', (.15, .16, .09), (.105, -.06, .56), mirror=True, bevel=.012); m.box('deep', (.15, .05, .24), (.105, -.16, .67), rot=(-12, 0, 0), mirror=True, bevel=.012); m.box('dark', (.40, .10, .08), (0, .21, .61), bevel=.012)
    panel(m, 'glass', (0, .287, .602), (-1, 0, 0), (0, -.17, .27), [(-.205, 0), (.205, 0), (.185, .31), (-.185, .31)], .016)
    m.tube('dark', [(.235, .31, .585), (.212, .115, .89), (.222, -.42, .90), (.225, -.84, .56)], .026, sides=6, mirror=True); m.box('dark', (.44, .32, .03), (0, -.38, .895), bevel=.006)
    m.plate('plate', rect(.50, .37, .08, at=(0, -.02)), .895, .917, bevel=.006); m.plate('team', rect(.42, .29, .06, at=(0, -.02)), .914, .934, bevel=.005)
    m.box('dark', (.38, .055, .06), (0, .180, .925), bevel=.008)
    for x in (.052, .140): m.box('glow', (.062, .02, .038), (x, .209, .925), mirror=True)
    # gun
    m.cyl('dark', .17, .035, (0, -.39, .90), sides=14, bevel=.008); t = m.part('turret', 'turret', (0, -.39, .93)); m.cyl('gun', .125, .03, (0, -.39, .935), sides=12, part=t)
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.13, -.19, .945), (.205, -.33, .945), (.205, -.46, .945), (.13, -.60, .945), (.095, -.23, 1.07), (.145, -.33, 1.085), (.145, -.45, 1.085), (.095, -.55, 1.075))], part=t, bevel=.012)
    m.cyl('dark', .075, .022, (0, -.43, 1.08), sides=12, part=t, bevel=.006); m.box('orange', (.012, .09, .04), (.185, -.395, 1.005), rot=(0, -23, 0), part=t, mirror=True)
    g = m.part('gun', 'gun', (0, -.38, 1.02), t, (1, 0, 0), .05); m.box('dark', (.115, .20, .115), (0, -.23, 1.02), part=g, bevel=.014)
    m.lathe('gun', [(.046, 0), (.052, .01), (.052, .27), (.034, .29), (.034, .49), (.050, .50), (.050, .61), (.030, .61), (.028, .54)], (0, -.18, 1.02), axis='y', sides=9, part=g); m.mark('muzzle', (0, .44, 1.02), g)
    m.box('dark', (.065, .12, .08), (-.105, -.20, 1.045), part=g, sym=False, bevel=.008); m.box('glow', (.045, .02, .035), (-.105, -.135, 1.05), part=g, sym=False)
    # engine, spare wheel, exhausts
    m.hull('paint', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.205, -.48, .50), (.205, -.48, .60), (.205, -.76, .60), (.18, -.90, .50))], bevel=.012); m.slats('metal', (.30, .17, .03), (0, -.565, .612), 4, frame='dark')
    tyre(m, (0, -.84, .585), .205, .13, part=0, lugs=9, rot=(0, -44, -90), mirror=False)
    m.tube('metal', [(.20, -.70, .50), (.245, -.84, .50), (.245, -.95, .64)], .034, sides=7, mirror=True)
    for s in (1, -1): m.mark('exhaust', (s * .245, -.97, .67), aim=(0, -.6, .8))
    # stores, sensor mast
    m.box('plate', (.17, .13, .11), (.375, -.50, .685), mirror=True, bevel=.012); m.box('dark', (.175, .022, .115), (.375, -.50, .685), mirror=True); lamp(m, (.375, -.925, .47), (.10, .02, .035))
    m.cyl('dark', .040, .05, (.375, -.71, .625), sides=8); m.cyl('metal', .020, .36, (.375, -.71, .65), sides=6)
    s = m.part('mast', 'spin', (.375, -.71, 1.0), value=.3); m.box('plate', (.17, .055, .085), (.375, -.71, 1.05), part=s, bevel=.010); m.box('glow', (.12, .02, .03), (.375, -.682, 1.05), part=s); m.box('dark', (.07, .07, .03), (.375, -.71, 1.0), part=s)
    antenna(m, (-.375, -.71, .625), .46); m.mark('smoke', (0, -.6, .7)); return done(m)


def al_worker():
    m = Model('al_worker', PALETTE, 5); R = .27; tyres(m, .775, ((.66, 'steer'), (-.32, 'wheel'), (-.92, 'wheel')), R, .25, lugs=10)
    # chassis; the box under the hopper hides the load while it is empty
    m.prism('dark', [(-.02, .27), (.82, .27), (.98, .42), (.98, .60), (-.02, .60)], .47); m.box('dark', (1.24, 1.32, .40), (0, -.58, .465), bevel=.02)
    for y in (.66, -.32, -.92): m.cyl('metal', .05, .20, (.46, y, .27), axis='x', sides=8, mirror=True)
    m.box('dark', (1.20, .10, .16), (0, -1.27, .50), bevel=.02); m.box('orange', (.16, .03, .06), (.40, -1.325, .50), mirror=True, bevel=.005); lamp(m, (.55, -1.325, .50), (.08, .02, .05))
    # hopper: white ribs, team colour plates in the bays
    first = m.count(); m.hull('plate', [(x, y, z) for y in (.03, .12) for x, z in ((.66, .60), (.885, .60), (.93, .74), (.81, 1.15), (.66, 1.15))], mirror=True, bevel=.014); last = m.count()
    for i in (1, 2, 3): m.repeat(first, (0, -.435 * i, 0), last=last)
    for i in range(3):
        y = -.1425 - .435 * i; clad(m, 'team', 0, (.900, .745), (.795, 1.10), .165, .03, .045, shift=y, mirror=True, bevel=.008); clad(m, 'paint', 0, (.865, .60), (.90, .73), .165, .03, 0, shift=y, mirror=True, bevel=.008)
    m.box('dark', (.10, 1.34, .52), (.72, -.58, .86), mirror=True); m.box('paint', (.15, 1.32, .035), (.735, -.58, 1.125), mirror=True, bevel=.008); m.box('dark', (1.34, 1.32, .03), (0, -.58, .672))
    for x in (.13, .37, .61): m.box('metal', (.05, 1.28, .014), (x, -.58, .690), mirror=True)
    for y in (-.145, -.58, -1.015): m.box('metal', (.03, .06, .44), (.675, y, .88), mirror=True)
    for x, y, r in ((-.55, -1.12, .10), (-.42, -1.17, .07), (.56, -1.10, .085), (.50, -.06, .08), (.33, -1.16, .06), (-.58, -.98, .06), (-.10, -1.15, .05)): lump(m, 'ore', (x, y, .70), r)
    clad(m, 'paint', -90, (1.235, .60), (1.215, 1.10), .64, .06, .10, corners=(1, 1, 0, 0), bevel=.014); clad(m, 'plate', -90, (1.30, .68), (1.285, 1.00), .40, .025, .06, bevel=.008)
    for x in (.10, .25): m.box('orange', (.07, .02, .24), (x, -1.325, .84), rot=(-2, 28, 0), mirror=True)
    clad(m, 'paint', 90, (.075, .60), (.075, 1.20), .64, .06, .10, bevel=.014); m.box('plate', (1.0, .09, .05), (0, .10, 1.215), bevel=.012)
    # golden load
    load = m.part('load', 'door', (0, -.58, .5), value=.62); n = 7; heap = lambda x, y: .22 + .34 * (1 - (x * x + y * y) / .80)
    grid = [((i / (n - 1) - .5) * 1.25 + (m.random.uniform(-.05, .05) if 0 < i < n - 1 else 0), (j / (n - 1) - .5) * 1.25 + (m.random.uniform(-.05, .05) if 0 < j < n - 1 else 0)) for j in range(n) for i in range(n)]
    m.mesh('ore', [(x, y - .58, heap(x, y) + m.random.uniform(-.035, .035)) for x, y in grid] + [(0, -.58, .10)], [[j * n + i, j * n + i + 1, (j + 1) * n + i + 1, (j + 1) * n + i] for j in range(n - 1) for i in range(n - 1)] + [[a, n * n, b] for a, b in [(i, i + 1) for i in range(n - 1)] + [(n * n - 1 - i, n * n - 2 - i) for i in range(n - 1)] + [(j * n + n - 1, j * n + 2 * n - 1) for j in range(n - 1)] + [((j + 1) * n, j * n) for j in range(n - 1)]], part=load, smooth=14, sym=False)
    for i in range(13): a, d = i * 2.4 + .5, .16 * math.sqrt(i); x, y = d * math.cos(a), d * math.sin(a); r = m.random.uniform(.10, .17); lump(m, 'ore', (x, y - .58, heap(x, y) + .02), r, part=load)
    # cab on the left
    m.hull('paint', [(x, y, z) for x, y, z in ((-.57, .15, .56), (.05, .15, .56), (-.57, 1.0, .56), (.05, 1.0, .56), (-.57, .15, .86), (.05, .15, .86), (-.57, 1.03, .84), (.05, 1.03, .84), (-.50, .20, 1.28), (-.02, .20, 1.28), (-.50, .70, 1.28), (-.02, .70, 1.28))], bevel=.018)
    panel(m, 'glass', (-.26, 1.022, .885), (-1, 0, 0), (0, -.315, .40), [(-.255, 0), (.255, 0), (.205, .45), (-.205, .45)], .018)
    panel(m, 'glass', (-.567, .60, .90), (0, -1, 0), (.062, 0, .36), [(-.32, 0), (.30, 0), (.27, .32), (-.10, .32)], .014); panel(m, 'glass', (.047, .60, .90), (0, 1, 0), (-.062, 0, .36), [(-.30, 0), (.32, 0), (.10, .32), (-.27, .32)], .014)
    m.plate('plate', rect(.56, .60, .09, at=(-.26, .45)), 1.27, 1.32, .012, bevel=.010); m.plate('team', rect(.44, .46, .07, at=(-.26, .44)), 1.315, 1.34, bevel=.006)
    m.box('dark', (.44, .06, .07), (-.26, .735, 1.325), bevel=.010)
    for i in range(4): m.box('glow', (.075, .02, .042), (-.41 + i * .10, .768, 1.325))
    m.box('dark', (.46, .03, .13), (-.26, 1.02, .70), bevel=.01)
    for x in (-.43, -.09): m.box('glow', (.09, .02, .06), (x, 1.036, .70))
    # engine and crane on the right
    m.hull('paint', [(x, y, z) for x, y, z in ((.12, .17, .56), (.57, .17, .56), (.12, .99, .56), (.57, .99, .56), (.12, .17, .84), (.55, .17, .84), (.12, .86, .84), (.55, .86, .84), (.12, .99, .74), (.55, .99, .74))], bevel=.016)
    m.slats('metal', (.32, .22, .03), (.335, .73, .855), 5, frame='dark'); m.box('orange', (.36, .02, .05), (.335, 1.0, .64), bevel=.004)
    m.tube('metal', [(.09, .24, .60), (.09, .24, 1.30), (.09, .20, 1.40)], .040, sides=8); m.cyl('dark', .055, .34, (.09, .24, .82), sides=9, bevel=.01); m.mark('exhaust', (.09, .18, 1.44), aim=(0, -.4, .9))
    m.cyl('dark', .15, .05, (.36, .38, .835), sides=14, bevel=.012); c = m.part('crane', 'sway', (.36, .38, .88), value=15)
    m.cyl('gun', .125, .07, (.36, .38, .885), sides=12, part=c, bevel=.012); m.box('plate', (.20, .25, .27), (.36, .37, 1.06), part=c, bevel=.024, taper=(.02, .03)); m.cyl('orange', .092, .24, (.24, .37, 1.14), axis='x', sides=12, part=c, bevel=.014)
    bar(m, 'plate', (.36, .34, 1.13), (.36, .84, 1.47), .130, .155, end=.8, part=c, bevel=.016); m.box('team', (.136, .22, .06), (.36, .585, 1.375), rot=(34.2, 0, 0), part=c, bevel=.004); piston(m, (.36, .52, .97), (.36, .78, 1.33), .036, part=c)
    m.cyl('orange', .078, .18, (.27, .85, 1.475), axis='x', sides=12, part=c, bevel=.012); bar(m, 'plate', (.36, .83, 1.48), (.36, 1.20, 1.22), .100, .118, end=.85, part=c, bevel=.014)
    m.cyl('dark', .062, .12, (.36, 1.21, 1.10), sides=10, part=c, bevel=.012)
    for a in (90, 210, 330): x, y = math.cos(math.radians(a)), math.sin(math.radians(a)); m.tube('metal', [(.36 + x * .03, 1.21 + y * .03, 1.12), (.36 + x * .125, 1.21 + y * .125, 1.04), (.36 + x * .07, 1.21 + y * .07, .92)], [.030, .030, .012], sides=5, part=c)
    m.mark('spark', (.36, 1.21, .92), c, aim=(0, 0, -1))
    # mudguards over the front wheels
    m.prism('team', [(.30, .50), (.38, .605), (.88, .605), (1.02, .47), (1.02, .50), (.89, .64), (.37, .64), (.28, .52)], .155, x=.755, mirror=True, bevel=.010); m.box('plate', (.27, .05, .022), (.755, .955, .568), rot=(-46, 0, 0), mirror=True, bevel=.006); m.box('dark', (.17, .24, .014), (.76, .58, .645), mirror=True, bevel=.004)
    # scoop
    s = m.part('scoop', 'sway', (0, .82, .46), axis=(1, 0, 0), value=8); m.hull('dark', [(x, y, z) for x in (.29, .39) for y, z in ((.78, .40), (.78, .52), (1.04, .22), (1.04, .42))], part=s, mirror=True, bevel=.012); piston(m, (.20, .86, .56), (.20, 1.06, .42), .034, part=s, mirror=True)
    m.prism('plate', [(1.035, .60), (1.0, .30), (1.07, .155), (1.33, .115), (1.33, .140), (1.105, .190), (1.055, .31), (1.085, .595)], .76, part=s, bevel=.008)
    m.prism('paint', [(1.02, .62), (.985, .30), (1.06, .135), (1.34, .10), (1.33, .20), (1.13, .63)], .022, x=.765, part=s, mirror=True, bevel=.006); m.box('orange', (1.48, .05, .03), (0, 1.055, .612), part=s, bevel=.006)
    first = m.count(); m.hull('metal', [(x, y, z) for x, y, z in ((.06, 1.29, .10), (.16, 1.29, .10), (.06, 1.29, .165), (.16, 1.29, .165), (.085, 1.43, .115), (.135, 1.43, .115), (.09, 1.42, .135), (.13, 1.42, .135))], part=s, mirror=True, bevel=.005); last = m.count()
    for i in (1, 2): m.repeat(first, (.255 * i, 0, 0), last=last)
    m.mark('smoke', (.3, .7, .9)); m.mark('smoke', (0, -.6, 1.1)); return done(m)


def al_aa():
    m = Model('al_aa', PALETTE, 4)
    # skirt: rubber core, glowing gap, armour plates around it
    hull = [(.30, 1.16), (-.30, 1.16), (-.80, .30), (-.80, -.92), (-.58, -1.16), (.58, -1.16), (.80, -.92), (.80, .30)]
    m.plate('dark', hull, .46, .66, .02); m.plate('rubber', inset(hull, .06), .32, .50, -.02); m.plate('glow', inset(hull, .015), .355, .395)
    f = [((.30, 1.16), (-.30, 1.16)), ((.80, .30), (.30, 1.16)), ((.80, -.31), (.80, .28)), ((.80, -.92), (.80, -.33)), ((.58, -1.16), (.80, -.92))]
    for i, (a, b) in enumerate(f):
        k = {} if i == 0 else dict(mirror=True); u = (V(b) - V(a)).normalized() * .02; out = V((u.y, -u.x)).normalized() * .035; a, b = V(a) + u + out, V(b) - u + out
        wall(m, ('plate', 'paint', 'plate', 'paint', 'plate')[i], a, b, .40, .64, .035, .06, .07, corners=(1, 1, .4, .4), bevel=.010, **k)
    # deck: nose, then three armour blocks on each side of a dark spine
    m.plate('dark', inset(hull, .10), .64, .70); m.plate('deep', [(.27, .50), (-.27, .50), (-.27, -1.10), (.27, -1.10)], .66, .755, bevel=.010)
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.24, 1.13, .655), (.19, 1.09, .715), (.25, .40, .655), (.21, .40, .815), (.13, .30, .825))], bevel=.012)
    top = lambda x, y: .812 - .16 * max(0, x - .30) - .085 * max(0, y - .04)
    for mat, line in (('team', [(.285, 1.10), (.765, .285), (.765, .045), (.285, .045)]), ('plate', [(.765, .015), (.765, -.40), (.285, -.40), (.285, .015)]), ('paint', [(.765, -.43), (.765, -.90), (.555, -1.125), (.285, -1.125), (.285, -.43)])):
        m.hull(mat, [(x, y, .655) for x, y in line] + [(x, y, top(x, y)) for x, y in inset(line[::-1], .038)], mirror=True, bevel=.012)
    m.box('dark', (.05, .30, .05), (.70, -.19, .755), rot=(0, 9, 0), mirror=True, bevel=.006); m.box('orange', (.22, .035, .014), (.50, -.345, .785), rot=(0, 9, 0), mirror=True)
    m.box('dark', (.30, .05, .07), (0, 1.135, .665), rot=(-20, 0, 0), bevel=.01); lamp(m, (.08, 1.165, .665), (.10, .02, .04)); lamp(m, (.42, .925, .60), (.12, .02, .04), rot=(0, 0, -60))
    # lift fans and jets
    fan(m, (.515, -.745, .775), .175, mirror=True, speed=2., rim='plate'); m.slats('metal', (.24, .36, .035), (0, -.80, .795), 6, frame='dark'); m.box('orange', (.24, .03, .014), (0, -.575, .795))
    m.lathe('dark', [(.09, 0), (.13, .02), (.13, .16), (.105, .17), (.09, .08), (0, .08)], (.34, -1.02, .66), axis=(90, 0, 0), sides=12, mirror=True, smooth=30); m.lathe('glow', [(.088, .10), (0, .10)], (.34, -1.02, .66), axis=(90, 0, 0), sides=12, mirror=True); m.mark('exhaust', (.34, -1.20, .66), aim=(0, -1, 0)); m.mark('exhaust', (-.34, -1.20, .66), aim=(0, -1, 0))
    m.box('team', (.020, .36, .10), (.822, -.02, .53), rot=(0, -16, 0), mirror=True, bevel=.005)
    # turret
    m.cyl('dark', .36, .06, (0, -.10, .775), sides=20, bevel=.012); t = m.part('turret', 'turret', (0, -.10, .82))
    m.hull('paint', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.20, .26, .83), (.30, .06, .83), (.30, -.34, .83), (.22, -.50, .83), (.15, .20, 1.02), (.19, .0, 1.17), (.19, -.32, 1.17), (.16, -.46, 1.08))], part=t, bevel=.014)
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.12, .30, .84), (.12, .30, .90), (.10, .02, 1.17), (.10, .03, 1.20), (.12, .24, 1.03))], part=t, bevel=.010); m.plate('team', rect(.30, .26, .06, at=(0, -.17)), 1.165, 1.19, part=t, bevel=.006)
    m.box('dark', (.12, .10, .10), (0, .22, 1.09), part=t, bevel=.012); m.box('glow', (.08, .02, .035), (0, .275, 1.10), part=t); m.cyl('gun', .10, .58, (-.29, -.05, 1.02), axis='x', sides=12, part=t)
    # two pods with two barrels each
    g = m.part('gun', 'gun', (0, -.05, 1.02), t, (1, 0, 0), .10); m.box('dark', (.24, .56, .20), (.42, -.10, 1.02), part=g, mirror=True, bevel=.016)
    m.hull('plate', [(x, y, z) for x, y, z in ((.32, .20, 1.08), (.54, .20, 1.03), (.32, .16, 1.15), (.50, .16, 1.15), (.32, -.42, 1.15), (.50, -.42, 1.15), (.57, .14, 1.02), (.57, -.40, 1.02), (.55, .14, .95), (.55, -.40, .95), (.32, -.46, 1.10), (.52, -.46, 1.10))], part=g, mirror=True, bevel=.012)
    m.plate('team', rect(.12, .34, .035, at=(.41, -.15)), 1.145, 1.168, part=g, mirror=True, bevel=.005)
    first = m.count(); m.lathe('gun', [(.052, 0), (.056, .01), (.056, .26), (.042, .28), (.039, .76), (.036, .77), (.036, .84), (.057, .86), (.057, 1.02), (.040, 1.03), (.030, 1.03), (.028, .94)], (.355, .16, 1.0), axis='y', sides=9, part=g, mirror=True)
    m.cyl('orange', .046, .035, (.355, .82, 1.0), axis='y', sides=9, part=g, mirror=True); m.repeat(first, (.135, 0, .0))
    for i in range(4): m.cyl('dark', .060, .022, (.4225, .22 + i * .055, 1.0), axis='y', sides=4, part=g, mirror=True)
    for x in (.355, -.355, .49, -.49): m.mark('muzzle', (x, 1.21, 1.0), g)
    # radar
    m.box('dark', (.14, .12, .12), (0, -.42, 1.15), part=t, bevel=.012); m.cyl('dark', .03, .10, (0, -.42, 1.20), sides=8, part=t); scanner(m, (0, -.42, 1.34), t, .30, .19)
    m.mark('smoke', (0, -.8, .85)); m.mark('smoke', (.4, .2, .8)); return done(m, 10)


def robot_arm(m, name, s, foot, elbow, wrist, size=1., swing=(9, 8), parent=0, colour='white'):
    """A robot arm on one side (s = 1 right, -1 left) with a turning foot, an upper arm and a forearm; the tool is up to the caller. Returns the forearm part."""
    foot, elbow, wrist = (V((s * p[0], p[1], p[2])) for p in (foot, elbow, wrist)); q = size; k = dict(sym=False)
    m.cyl('dark', .15 * q, .05 * q, foot, sides=14, bevel=.012 * q, part=parent, **k); a = m.part(name, 'sway', foot, parent, (0, 0, 1), s * swing[0]); top = foot + V((0, 0, .20 * q))
    m.cyl('gun', .125 * q, .07 * q, foot + V((0, 0, .05 * q)), sides=12, bevel=.012 * q, part=a, **k); m.box(colour, (.17 * q, .20 * q, .20 * q), foot + V((0, 0, .19 * q)), part=a, bevel=.022 * q, taper=(.02 * q, .02 * q), **k)
    m.cyl('orange', .085 * q, .23 * q, top + V((-.115 * q, 0, .04 * q)), axis='x', sides=12, bevel=.014 * q, part=a, **k); up = V((0, -.5, 1))
    bar(m, colour, top + V((0, 0, .04 * q)), elbow, .115 * q, .15 * q, up, .80, part=a, bevel=.018 * q, **k); d = (elbow - top).normalized(); side = V((.075 * q * s, 0, 0)); piston(m, top + side + d * .10 * q, elbow + side * .9 - d * .06, .030 * q, part=a, **k)
    b = m.part(name + '2', 'sway', elbow, a, (1, 0, 0), swing[1]); m.cyl('orange', .075 * q, .20 * q, elbow + V((-.10 * q, 0, 0)), axis='x', sides=12, bevel=.012 * q, part=b, **k)
    bar(m, colour, elbow, wrist, .095 * q, .12 * q, (0, 0, 1), .78, part=b, bevel=.014 * q, **k); m.tube('dark', [elbow + V((0, 0, .10 * q)), elbow.lerp(wrist, .5) + V((0, 0, .11 * q)), wrist + V((0, 0, .05 * q))], .022 * q, sides=6, part=b, **k)
    m.cyl('dark', .058 * q, .16 * q, wrist + V((-.08 * q, 0, 0)), axis='x', sides=10, bevel=.01 * q, part=b, **k); return b


def al_repair():
    m = Model('al_repair', PALETTE, 6)
    m.tracks(.68, .36, [(y, .19) for y in (-.66, -.33, 0, .33, .66)], .165, idler=[(-1.00, .34, .14), (1.00, .36, .14)], top=.54)
    m.prism('dark', [(-1.12, .30), (-.96, .17), (.88, .17), (1.10, .36), (1.10, .58), (-1.12, .58)], .49)
    # mudguards in blocks, team colour on the last one
    for y0, y1, mat in ((-1.19, -.665, 'team'), (-.64, .02, 'paint'), (.045, .36, 'plate')): m.hull(mat, [(x, y, z) for y in (y0, y1) for x, z in ((.49, .54), (.49, .68), (.78, .68), (.90, .57), (.90, .42), (.85, .40))], mirror=True, bevel=.012)
    m.hull('paint', [(.49, .385, .54), (.49, .385, .68), (.78, .385, .68), (.90, .385, .57), (.90, .385, .42), (.85, .385, .40), (.49, 1.20, .46), (.49, 1.12, .56), (.76, 1.12, .56), (.86, 1.16, .47), (.86, 1.18, .40)], mirror=True, bevel=.012)
    for y in (.95, .87): m.box('orange', (.18, .035, .012), (.64, y, .608 + (.95 - y) * .163), rot=(-9, 0, 0), mirror=True)
    m.box('dark', (.24, .05, .055), (.65, 1.165, .505), mirror=True, bevel=.006); lamp(m, (.65, 1.192, .505), (.18, .02, .035)); m.box('dark', (.10, .22, .02), (.68, -.93, .688), mirror=True, bevel=.005); lamp(m, (.80, -1.195, .58), (.10, .02, .04))
    # bow with a winch
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.47, .96, .60), (.47, 1.13, .55), (.47, 1.20, .42), (.47, 1.14, .34), (.47, .90, .50))], bevel=.014); m.box('dark', (.44, .06, .12), (0, 1.195, .43), rot=(-8, 0, 0), bevel=.012); m.cyl('metal', .042, .34, (-.17, 1.225, .43), axis='x', sides=9); m.box('orange', (.07, .06, .10), (0, 1.25, .41), bevel=.012)
    # narrow cab between the arms
    m.hull('paint', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.35, .18, .56), (.35, 1.02, .56), (.37, .16, .84), (.37, 1.05, .80), (.29, .22, 1.20), (.29, .68, 1.20))], bevel=.018)
    panel(m, 'glass', (0, 1.034, .845), (-1, 0, 0), (0, -.350, .385), [(-.325, 0), (.325, 0), (.265, .47), (-.265, .47)], .018); m.box('paint', (.045, .03, .50), (0, .865, 1.045), rot=(42, 0, 0), bevel=.008)
    panel(m, 'glass', (.368, .58, .87), (0, 1, 0), (-.078, 0, .36), [(-.33, 0), (.36, 0), (.12, .31), (-.31, .31)], .014, mirror=True); m.box('dark', (.60, .04, .07), (0, 1.055, .725), rot=(4, 0, 0), bevel=.012); m.box('glow', (.12, .025, .04), (.19, 1.075, .725), mirror=True)
    m.plate('plate', rect(.66, .54, .10, at=(0, .45)), 1.19, 1.24, .012, bevel=.012); m.plate('team', rect(.52, .40, .08, at=(0, .45)), 1.235, 1.26, bevel=.007); m.box('dark', (.46, .05, .055), (0, .70, 1.250), bevel=.01); m.box('glow', (.08, .02, .03), (.07, .728, 1.255), mirror=True); m.box('glow', (.08, .02, .03), (.18, .728, 1.255), mirror=True)
    # beacon
    m.cyl('dark', .062, .035, (-.15, .34, 1.255), sides=10); b = m.part('beacon', 'spin', (-.15, .34, 1.31), value=1.); m.cyl('amber', .052, .070, (-.15, .34, 1.29), r2=.036, sides=9, part=b); m.box('dark', (.030, .085, .080), (-.115, .34, 1.325), part=b, sym=False)
    # workshop deck: generator, a spare gun barrel in its cradle, road wheels, crates
    m.plate('floor', rect(.96, 1.30, .06, at=(0, -.52)), .57, .60); m.box('deep', (.70, .30, .30), (0, -.03, .75), bevel=.022); m.slats('metal', (.46, .20, .035), (0, -.03, .905), 6, frame='dark'); strip(m, (0, -.183, .80), (.40, .03, .045), rot=(90, 0, 0))
    m.cyl('metal', .045, .42, (.29, .075, .80), sides=9, mirror=True); m.cyl('dark', .058, .13, (.29, .075, 1.12), sides=9, mirror=True, bevel=.01)
    for s in (1, -1): m.mark('exhaust', (s * .29, .075, 1.27), aim=(0, 0, 1))
    m.lathe('gun', [(.060, 0), (.070, .015), (.070, .30), (.052, .33), (.050, .70), (.074, .72), (.078, .75), (.078, .87), (.062, .89), (.042, .89), (.040, .82)], (.27, -.24, .74), axis=(90, 0, 0), sides=11, sym=False)
    for y in (-.36, -.84): m.box('orange', (.20, .06, .12), (.27, y, .65), sym=False, bevel=.010); m.box('dark', (.17, .07, .03), (.27, y, .815), sym=False, bevel=.006)
    for z in (.65, .76): m.lathe('rubber', [(.10, -.045), (.165, -.045), (.175, -.03), (.175, .03), (.165, .045), (.10, .045)], (-.24, -.42, z), sides=14, sym=False, smooth=30); m.lathe('metal', [(.115, -.02), (.115, .035), (.05, .015), (.05, .05), (0, .05)], (-.24, -.42, z), sides=10, sym=False)
    crate(m, (-.25, -.82, .60), (.36, .26, .24), 'plate'); crate(m, (-.27, -.82, .84), (.24, .18, .13), 'orange', 10); m.box('dark', (.98, .06, .20), (0, -1.15, .65), bevel=.014); m.box('metal', (.60, .05, .05), (0, -1.165, .765), bevel=.01)
    # two arms like those of a crab: shoulders beside the cab, elbows behind, tools in front of the bow
    for s in (1, -1):
        m.plate('dark', ring(.205, 10), .66, .705, .01, at=(s * .665, -.12, 0), sym=False, bevel=.010)
        b = robot_arm(m, 'arm', s, (.665, -.12, .70), (.715, -.64, 1.40), (.575, .97, 1.24), 1.50, (6, 6)); k = dict(part=b, sym=False); e, w = V((s * .715, -.64, 1.40)), V((s * .575, .97, 1.24)); bar(m, 'team', e.lerp(w, .13), e.lerp(w, .60), .185, .215, end=.92, bevel=.014, **k); bar(m, 'dark', e.lerp(w, .60), e.lerp(w, .635), .175, .205, **k)
        d = V((-s * .10, .62, -.78)).normalized(); q = w + d * .03; m.tube('gun', [q, q + d * .20], .082, sides=10, **k); m.tube('orange', [q + d * .17, q + d * .225], .092, sides=10, **k)
        if s > 0: m.tube('metal', [q + d * .22, q + d * .41], [.052, .030], sides=8, **k); m.tube('glow', [q + d * .40, q + d * .455], .030, sides=7, **k)
        else:
            for a in (-1, 1): o = V((a, 0, 0)); bar(m, 'metal', q + d * .20 + o * .045, q + d * .33 + o * .125, .050, .085, end=.9, **k); bar(m, 'metal', q + d * .315 + o * .125, q + d * .48 + o * .040, .044, .078, end=.6, **k)
        m.mark('spark', q + d * .50, b, aim=tuple(d))
    m.mark('smoke', (0, -.5, .8)); m.mark('smoke', (0, .1, 1.0)); return done(m)


def al_artillery():
    m = Model('al_artillery', PALETTE, 8)
    m.tracks(.70, .36, [(y, .19) for y in (-.92, -.60, -.28, .04, .36)], .165, idler=[(-1.23, .35, .14), (.70, .37, .14)], top=.55)
    m.prism('dark', [(-1.28, .32), (-1.12, .17), (.60, .17), (.82, .38), (.82, .58), (-1.28, .58)], .50)
    m.prism('deep', [(-1.32, .57), (-1.32, .67), (.24, .70), (.40, .70), (.86, .55), (.88, .47)], .51, taper=.02, bevel=.014)
    hatch(m, (-.32, .30, .70), .12); periscopes(m, (-.32, .30, .71), .15, 0); m.slats('metal', (.32, .22, .035), (.30, .29, .712), 5, frame='dark')
    for x in (.09, .27, .45): m.box('track', (.15, .10, .04), (x, .66, .628), rot=(-18, 0, 0), mirror=True, bevel=.008)
    # mudguards: high cut, the running gear shows
    for y0, y1, mat in ((-1.34, -.80, 'paint'), (-.775, -.235, 'team'), (-.21, .33, 'paint')): m.hull(mat, [(x, y, z) for y in (y0, y1) for x, z in ((.50, .55), (.50, .72), (.80, .72), (.93, .61), (.93, .44), (.88, .42))], mirror=True, bevel=.012)
    m.hull('paint', [(.50, .355, .55), (.50, .355, .72), (.80, .355, .72), (.93, .355, .61), (.93, .355, .44), (.88, .355, .42), (.50, .95, .50), (.50, .87, .60), (.78, .87, .60), (.88, .91, .50), (.88, .93, .43)], mirror=True, bevel=.012)
    for y in (.73, .65): m.box('orange', (.18, .035, .012), (.64, y, .652 + (.73 - y) * .23), rot=(-13, 0, 0), mirror=True)
    m.box('dark', (.22, .05, .055), (.66, .915, .545), mirror=True, bevel=.006); lamp(m, (.66, .942, .545), (.17, .02, .035)); lamp(m, (.80, -1.345, .60), (.10, .02, .04))
    for y in (-.04, .19): m.box('plate', (.24, .19, .10), (.64, y, .77), mirror=True, bevel=.012); m.box('dark', (.245, .024, .104), (.64, y, .77), mirror=True)
    # stabilisers: two spades folded up at the back, two jacks in front
    m.hull('dark', [(x, y, z) for x in (.27, .37) for y, z in ((-1.22, .34), (-1.22, .56), (-1.50, .62), (-1.50, .78))], mirror=True, bevel=.012); piston(m, (.20, -1.26, .44), (.20, -1.50, .56), .036, mirror=True)
    m.hull('plate', [(x, y, z) for x, y, z in ((.10, -1.50, .30), (.54, -1.50, .30), (.10, -1.57, .30), (.54, -1.57, .30), (.10, -1.50, .80), (.54, -1.50, .80), (.10, -1.53, .82), (.54, -1.53, .82))], mirror=True, bevel=.012)
    for x in (.18, .32, .46): m.box('orange', (.055, .02, .30), (x, -1.565, .56), rot=(3, 24, 0), mirror=True)
    m.box('dark', (.16, .18, .20), (.34, .89, .52), mirror=True, bevel=.016); m.cyl('plate', .062, .42, (.34, .98, .30), sides=9, mirror=True, bevel=.012); m.cyl('metal', .036, .16, (.34, .98, .16), sides=8, mirror=True); m.plate('dark', ring(.13), .11, .165, .02, at=(.34, .98, 0), mirror=True, bevel=.008)
    # turntable with two cheeks
    m.cyl('dark', .50, .06, (0, -.40, .69), sides=22, bevel=.012); t = m.part('turret', 'turret', (0, -.40, .74))
    m.plate('deep', rect(.36, 1.16, .12, (1, 0, 0, 1), at=(.40, -.44)), .75, .84, .01, part=t, mirror=True, bevel=.014); m.box('deep', (.50, .22, .08), (0, .03, .79), part=t, bevel=.012); m.box('deep', (.50, .16, .08), (0, -.94, .79), part=t, bevel=.012)
    side = [(-.80, .83), (-.76, 1.12), (-.56, 1.46), (-.26, 1.46), (.10, 1.12), (.14, .83)]; panel(m, 'plate', (.245, 0, 0), (0, 1, 0), (0, 0, 1), side, .09, part=t, mirror=True, bevel=.016)
    panel(m, 'team', (.335, 0, 0), (0, 1, 0), (0, 0, 1), [(-.70, .90), (-.68, 1.10), (-.54, 1.36), (-.30, 1.36), (.0, 1.08), (.03, .90)], .022, .008, part=t, mirror=True, bevel=.005); m.cyl('metal', .115, .07, (.335, -.42, 1.26), axis='x', sides=14, part=t, mirror=True, bevel=.014); m.cyl('dark', .060, .09, (.335, -.42, 1.26), axis='x', sides=10, part=t, mirror=True, bevel=.01)
    wall(m, 'paint', (.58, .12), (.35, .20), .84, 1.20, .035, .06, .06, part=t, mirror=True, bevel=.010); m.box('dark', (.16, .30, .20), (.46, -.02, .93), part=t, mirror=True, bevel=.016); m.box('glow', (.10, .02, .05), (.46, -.175, .97), rot=(-20, 0, 0), part=t, mirror=True)
    # shells in racks
    m.box('dark', (.20, .44, .10), (.47, -.72, .88), part=t, mirror=True, bevel=.012); first = m.count(); at = (.425, -.88, .90); k = dict(part=t, mirror=True)
    m.lathe('metal', [(.046, 0), (.046, .20)], at, sides=9, **k); m.lathe('orange', [(.047, .20), (.047, .235), (.043, .25)], at, sides=9, **k); m.lathe('white', [(.043, .25), (.030, .32), (.010, .37), (0, .37)], at, sides=9, smooth=60, **k); last = m.count()
    for x, y in ((.095, 0), (0, .105), (.095, .105), (0, .21), (.095, .21), (0, .315), (.095, .315)): m.repeat(first, (x, y, 0), last=last)
    # the gun
    g = m.part('gun', 'gun', (0, -.42, 1.26), t, (1, 0, 0), .20); m.hull('dark', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.17, -.62, 1.13), (.17, .22, 1.13), (.17, -.62, 1.38), (.17, .10, 1.38), (.12, .36, 1.16), (.12, .30, 1.36))], part=g, bevel=.018)
    m.box('gun', (.27, .20, .27), (0, -.70, 1.26), part=g, bevel=.024); m.box('metal', (.13, .05, .15), (0, -.805, 1.26), part=g, bevel=.012); m.box('orange', (.275, .035, .275), (0, -.63, 1.26), part=g, bevel=.01)
    m.cyl('metal', .046, .66, (.095, -.36, 1.415), axis='y', sides=9, part=g, mirror=True, bevel=.012); m.box('dark', (.32, .06, .07), (0, .20, 1.41), part=g, bevel=.01); m.box('dark', (.32, .06, .07), (0, -.22, 1.41), part=g, bevel=.01); m.box('team', (.30, .30, .035), (0, -.42, 1.475), part=g, bevel=.010)
    m.lathe('gun', [(.115, 0), (.115, .30), (.098, .34), (.088, 1.10), (.080, 1.72)], (0, .30, 1.26), axis='y', sides=14, part=g); m.lathe('team', [(.120, 0), (.134, .015), (.129, .50), (.115, .515)], (0, .46, 1.26), axis='y', sides=14, part=g); m.lathe('white', [(.112, 0), (.123, .015), (.118, .50), (.106, .515)], (0, 1.06, 1.26), axis='y', sides=14, part=g)
    m.cyl('orange', .126, .05, (0, .99, 1.26), axis='y', sides=14, part=g, bevel=.008); m.cyl('orange', .106, .045, (0, 1.63, 1.26), axis='y', sides=14, part=g, bevel=.008)
    for i in range(3): m.hull('gun', [(s * x, 1.86 + i * .135 + y, 1.26 + z) for s in (-1, 1) for x, y in ((.185, -.050), (.210, .022), (.11, .050)) for z in (-.085, .085)] + [(s * .06, 1.86 + i * .135, 1.26 + q * .13) for s in (-1, 1) for q in (-1, 1)], part=g, bevel=.010)
    m.cyl('gun', .086, .40, (0, 1.80, 1.26), axis='y', sides=12, part=g); m.cyl('dark', .058, .02, (0, 2.195, 1.26), axis='y', sides=10, part=g); m.mark('muzzle', (0, 2.24, 1.26), g)
    m.box('dark', (.07, .16, .10), (.225, -.52, 1.52), part=t, sym=False, bevel=.012); m.box('glass', (.05, .02, .07), (.225, -.435, 1.52), part=t, sym=False); antenna(m, (-.52, -.92, .84), .80, t)
    m.mark('exhaust', (.30, .29, .76), aim=(0, 0, 1)); m.mark('smoke', (0, -.9, .9)); m.mark('smoke', (.3, .3, .8)); return done(m)


def al_railgun():
    m = Model('al_railgun', PALETTE, 9)
    # four short track units
    for y in (.72, -.72): m.tracks(.81, .40, [(y + d, .19) for d in (-.29, 0, .29)], .165, idler=[(y - .50, .39, .14), (y + .50, .39, .14)], top=.58)
    m.prism('dark', [(-1.30, .36), (-1.10, .22), (1.10, .22), (1.34, .42), (1.32, .56), (.60, .79), (-1.30, .82)], .59); m.box('dark', (1.70, .30, .30), (0, 0, .50), bevel=.03)
    for y in (.72, -.72):
        m.hull('paint', [(x, y + s * d, z) for s in (-1, 1) for x, z, d in ((.60, .56, .60), (.60, .80, .52), (.86, .80, .50), (1.04, .64, .54), (1.04, .40, .54), (.98, .37, .54))], mirror=True, bevel=.016)
        panel(m, 'plate', (1.04, y, .37), (0, 1, 0), (0, 0, 1), [(-.44, .05), (.44, .05), (.44, .15), (.34, .25), (-.34, .25), (-.44, .15)], .028, .006, mirror=True, bevel=.006)
        m.plate('team', rect(.20, .74, .05, at=(.73, y)), .795, .820, mirror=True, bevel=.006); m.bolts('metal', [(.955, y + d, .735) for d in (-.40, .40)], .020, up=(.7, 0, .8), mirror=True); m.box('dark', (.025, .30, .05), (.955, y, .722), rot=(0, 41, 0), mirror=True)
    m.box('orange', (.20, .035, .014), (.73, 1.165, .815), mirror=True); lamp(m, (.80, 1.285, .60), (.22, .03, .045), rot=(20, 0, 0)); lamp(m, (.80, -1.285, .60), (.22, .03, .045), rot=(-20, 0, 0))
    # bow
    m.hull('paint', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.58, .20, .82), (.58, .58, .84), (.50, 1.38, .58), (.46, 1.42, .48), (.58, .20, .74))], bevel=.018)
    m.hull('plate', [(x, y, z) for x, y, z in ((.05, .66, .815), (.05, .66, .85), (.05, 1.34, .595), (.05, 1.34, .63), (.50, .66, .815), (.50, .66, .85), (.43, 1.34, .595), (.43, 1.34, .63))], mirror=True, bevel=.010); m.box('dark', (.70, .05, .09), (0, 1.405, .53), bevel=.014); lamp(m, (.26, 1.435, .53), (.13, .02, .04))
    hatch(m, (.28, .40, .83), .13, mirror=True)
    # engine deck
    m.box('dark', (1.04, .46, .03), (0, -1.05, .825)); m.slats('metal', (.42, .38, .04), (.27, -1.05, .845), 7, frame='dark', mirror=True); m.box('plate', (1.10, .10, .16), (0, -1.335, .757), bevel=.016)
    m.cyl('dark', .085, .20, (.36, -1.30, .80), axis='y', rot=(58, 0, 0), sides=12, mirror=True, bevel=.014)
    for s in (1, -1): m.mark('exhaust', (s * .36, -1.42, .90), aim=(0, -.6, .8))
    # turret: two armoured halves with the gun between them
    m.cyl('dark', .58, .06, (0, -.22, .82), sides=24, bevel=.012); t = m.part('turret', 'turret', (0, -.22, .88)); m.plate('dark', [(.55, .15), (.30, .34), (-.30, .34), (-.55, .15), (-.60, -.60), (-.40, -.92), (.40, -.92), (.60, -.60)], .87, .95, part=t, bevel=.012)
    m.hull('paint', [(x, y, z) for x, y, z in ((.235, .30, .93), (.44, .28, .93), (.66, .0, .93), (.68, -.52, .93), (.50, -.90, .93), (.235, -.90, .93), (.235, .10, 1.26), (.40, .06, 1.26), (.50, -.08, 1.26), (.52, -.50, 1.26), (.42, -.72, 1.26), (.235, -.72, 1.26))], part=t, mirror=True, bevel=.018)
    m.hull('team', [(x, y, z) for z0 in (0, .026) for x, y, z in ((.275, .02, 1.255 + z0), (.40, .0, 1.255 + z0), (.465, -.11, 1.255 + z0), (.48, -.46, 1.255 + z0), (.40, -.64, 1.255 + z0), (.275, -.64, 1.255 + z0))], part=t, mirror=True, bevel=.006)
    wall(m, 'plate', (.70, -.02), (.46, .31), .94, 1.17, .04, .05, .10, part=t, mirror=True, bevel=.010); wall(m, 'plate', (.72, -.50), (.70, -.06), .94, 1.16, .035, .05, .10, part=t, mirror=True, bevel=.010); wall(m, 'plate', (.54, -.89), (.72, -.54), .94, 1.14, .035, .05, .10, part=t, mirror=True, bevel=.010)
    # capacitor bank behind the turret
    m.hull('dark', [(q * x, y, z) for q in (-1, 1) for x, y, z in ((.42, -.90, .94), (.42, -1.10, .97), (.42, -.88, 1.20), (.42, -1.06, 1.16), (.36, -.90, 1.24), (.36, -1.02, 1.22))], part=t, bevel=.018)
    for x in (.09, .26): m.box('plate', (.135, .24, .05), (x, -.985, 1.215), rot=(-14, 0, 0), part=t, mirror=True, bevel=.012); m.box('glow', (.030, .17, .02), (x, -.985, 1.243), rot=(-14, 0, 0), part=t, mirror=True)
    m.box('dark', (.12, .12, .11), (.36, .02, 1.33), part=t, sym=False, bevel=.014); m.box('glow', (.08, .02, .04), (.36, .085, 1.34), part=t, sym=False); antenna(m, (-.46, -.66, 1.24), .55, t)
    # railgun: two rails in cut armour, coils across them, light between them
    g = m.part('gun', 'gun', (0, -.48, 1.14), t, (1, 0, 0), .22); z = 1.14; m.box('dark', (.42, .54, .30), (0, -.50, z), part=g, bevel=.032); m.box('plate', (.32, .36, .05), (0, -.48, z + .160), part=g, bevel=.012); m.box('team', (.20, .24, .03), (0, -.48, z + .185), part=g, bevel=.008)
    m.box('gun', (.10, 2.06, .22), (.135, .74, z), part=g, mirror=True, bevel=.014); m.box('glow', (.15, 1.92, .04), (0, .70, z - .03), part=g)
    m.hull('gun', [(x, y, z + q) for x, y, q in ((.085, 1.76, -.11), (.185, 1.76, -.11), (.085, 1.76, .11), (.185, 1.76, .11), (.115, 2.12, -.05), (.18, 2.12, -.05), (.115, 2.12, .05), (.18, 2.12, .05))], part=g, mirror=True, bevel=.010)
    first = m.count(); m.hull('plate', [(x, y, z + q) for x, y, q in ((.175, .02, -.125), (.175, .02, .15), (.175, .41, -.125), (.175, .41, .15), (.235, .05, .15), (.235, .38, .15), (.268, .06, .07), (.268, .37, .07), (.268, .06, -.125), (.268, .37, -.125))], part=g, mirror=True, bevel=.012); last = m.count()
    for i in (1, 2): m.repeat(first, (0, .54 * i, 0), last=last)
    first = m.count(); m.box('dark', (.51, .115, .335), (0, .485, z), part=g, bevel=.020); m.box('glow', (.30, .028, .02), (0, .485, z + .170), part=g); m.box('glow', (.02, .040, .18), (.257, .485, z), part=g, mirror=True); last = m.count()
    for i in (-1, 1, 2): m.repeat(first, (0, .54 * i, 0), last=last)
    m.box('orange', (.115, .045, .23), (.135, 1.70, z), part=g, mirror=True, bevel=.006); m.mark('muzzle', (0, 2.14, z), g)
    m.mark('smoke', (0, -1.0, .9)); m.mark('smoke', (.4, .9, .8)); return done(m)


def al_heli():
    m = Model('al_heli', PALETTE, 12)
    # skids
    m.tube('dark', [(.27, .62, .08), (.29, .50, .025), (.29, -.50, .025), (.27, -.60, .06)], .025, sides=6, mirror=True)
    for y in (.34, -.34): bar(m, 'dark', (.16, y, .26), (.29, y, .03), .05, .035, mirror=True)
    # body
    m.hull('paint', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.17, .46, .22), (.17, -.52, .24), (.29, .40, .42), (.29, -.50, .44), (.25, .30, .74), (.23, -.52, .74), (.14, -.74, .40), (.14, -.74, .68))], bevel=.018)
    m.hull('paint', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.13, 1.02, .24), (.17, .44, .21), (.09, 1.24, .36), (.215, .42, .42), (.15, 1.05, .46), (.215, .40, .56), (.07, 1.22, .43))], bevel=.014)
    m.hull('glass', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.135, 1.08, .455), (.20, .60, .53), (.195, .30, .60), (.10, .96, .57), (.13, .66, .74), (.125, .34, .82))], bevel=.012)
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.215, .42, .57), (.175, .42, .74), (.10, .41, .82), (.215, .35, .57), (.175, .35, .76), (.10, .34, .84))], bevel=.008)
    m.box('paint', (.285, .035, .03), (0, .655, .750), rot=(20, 0, 0), bevel=.007); bar(m, 'paint', (.135, .652, .752), (.212, .595, .525), .036, .022, mirror=True); bar(m, 'paint', (0, .985, .572), (0, .66, .756), .030, .022)
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.125, 1.065, .475), (.060, 1.215, .447), (.125, 1.065, .44), (.060, 1.215, .42))], bevel=.006); m.box('dark', (.015, .20, .05), (.222, .52, .47), rot=(0, 0, 4), mirror=True, bevel=.004)
    # engines on the back
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.15, .26, .74), (.15, -.60, .72), (.105, .20, .93), (.11, -.42, .97), (.09, -.64, .84))], bevel=.018); m.plate('team', rect(.15, .40, .04, at=(0, -.12)), .945, .972, bevel=.006, rot=(-3.6, 0, 0))
    m.hull('deep', [(x, y, z) for x, y, z in ((.13, .30, .64), (.30, .28, .62), (.13, .28, .84), (.27, .26, .82), (.13, -.40, .66), (.30, -.40, .64), (.13, -.40, .88), (.26, -.40, .84))], mirror=True, bevel=.016); m.box('dark', (.11, .03, .13), (.21, .285, .74), mirror=True, bevel=.006); m.box('glow', (.07, .02, .03), (.21, .30, .70), mirror=True)
    m.slats('metal', (.10, .30, .03), (.205, -.06, .868), 6, frame='dark', mirror=True); m.box('orange', (.11, .025, .015), (.205, -.27, .866), mirror=True); m.box('dark', (.13, .13, .02), (0, -.46, .952), rot=(18, 0, 0), bevel=.005); m.box('dark', (.012, .30, .06), (.304, -.12, .72), mirror=True, bevel=.004)
    m.lathe('dark', [(.055, 0), (.075, .02), (.080, .16), (.060, .17), (.055, .06), (0, .06)], (.20, -.38, .76), rot=(14, 0, 0), axis=(90, 0, 0), sides=10, mirror=True, smooth=30); m.lathe('glow', [(.054, .10), (0, .10)], (.20, -.38, .76), rot=(14, 0, 0), axis=(90, 0, 0), sides=10, mirror=True)
    for s in (1, -1): m.mark('exhaust', (s * .20, -.60, .72), aim=(0, -1, -.2))
    # tail
    m.hull('paint', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.13, -.68, .44), (.13, -.68, .66), (.055, -1.28, .55), (.055, -1.28, .66))], bevel=.014); m.box('orange', (.16, .045, .02), (0, -1.00, .668), bevel=.004); m.box('dark', (.29, .045, .27), (0, -.685, .55), bevel=.014); m.box('plate', (.13, .22, .022), (0, -.84, .668), bevel=.006)
    m.hull('plate', [(x, y, z) for x, y, z in ((.03, -1.05, .60), (.03, -1.30, .60), (.44, -1.24, .62), (.44, -1.38, .62), (.03, -1.05, .635), (.03, -1.30, .635), (.44, -1.24, .64), (.44, -1.38, .64))], mirror=True, bevel=.006)
    m.hull('team', [(x, y, z) for x, y, z in ((.42, -1.14, .50), (.42, -1.36, .50), (.45, -1.14, .50), (.45, -1.36, .50), (.52, -1.32, 1.0), (.52, -1.46, 1.0), (.54, -1.32, 1.0), (.54, -1.46, 1.0), (.46, -1.12, .64), (.43, -1.12, .64))], mirror=True, bevel=.006)
    # ring ducts
    c = (.88, -.17, .62); hoop(m, 'plate', [(.345, -.10), (.405, -.10), (.432, -.05), (.432, .030), (.420, .045), (.345, .045)], c, sides=20, mirror=True, smooth=25); hoop(m, 'team', [(.338, .040), (.428, .040), (.410, .092), (.352, .092)], c, sides=20, mirror=True, smooth=25)
    for y in (.10, -.44): m.hull('paint', [(x, y + d, z) for x, d, z in ((.24, .09, .56), (.24, -.09, .56), (.24, .07, .68), (.24, -.07, .68), (.62, .06 - (y + .17) * .25, .57), (.62, -.06 - (y + .17) * .25, .57), (.62, .05 - (y + .17) * .25, .67), (.62, -.05 - (y + .17) * .25, .67))], mirror=True, bevel=.010)
    first = m.count(); q = facing(45); m.box('deep', (.115, .10, .120), V(c) + V(q(0, .388, -.012)), rot=(0, 0, 45), mirror=True, sym=False, bevel=.012); m.box('dark', (.06, .045, .02), V(c) + V(q(0, .388, .094)), rot=(0, 0, 45), mirror=True, sym=False, bevel=.004); m.repeat(first, about=c, turns=(90, 180, 270))
    for y in (.10, -.44): m.box('plate', (.20, .075, .022), (.375, y, .680), mirror=True, bevel=.006); m.box('orange', (.025, .080, .024), (.405, y, .681), mirror=True)
    for a in (90, 210, 330): bar(m, 'dark', V(c) + V((0, 0, -.06)), V(c) + V((.35 * math.cos(math.radians(a)), .35 * math.sin(math.radians(a)), -.06)), .035, .05, mirror=True)
    m.cyl('dark', .075, .09, V(c) + V((0, 0, -.09)), sides=12, mirror=True, bevel=.01); r = m.part('rotor', 'spin', c, value=3.); first = m.count()
    m.box('gun', (.23, .085, .012), V(c) + V((.165, 0, .02)), rot=(20, 0, 0), part=r, mirror=True); m.box('white', (.045, .085, .013), V(c) + V((.302, 0, .02)), rot=(20, 0, 0), part=r, mirror=True); m.repeat(first, about=c, turns=(72, 144, 216, 288)); m.cyl('metal', .055, .07, V(c) + V((0, 0, .0)), sides=10, r2=.03, part=r, mirror=True, bevel=.01)
    # stub wings with rocket pods
    m.hull('plate', [(x, y, z) for x, y, z in ((.20, .56, .36), (.20, .26, .36), (.20, .54, .42), (.20, .28, .42), (.74, .50, .34), (.74, .32, .34), (.74, .49, .375), (.74, .33, .375))], mirror=True, bevel=.008); m.box('dark', (.018, .22, .012), (.325, .405, .413), rot=(0, 4.8, 0), mirror=True); m.box('team', (.14, .13, .014), (.62, .405, .389), rot=(0, 4.8, 0), mirror=True, bevel=.004); first = m.count(); p = (.47, .16, .29)
    m.lathe('paint', [(.05, 0), (.085, .05), (.088, .46), (.080, .50)], p, axis='y', sides=10, mirror=True, smooth=40); m.cyl('orange', .090, .035, (.47, .56, .29), axis='y', sides=10, mirror=True)
    for i in range(5): m.cyl('dark', .021, .02, (.47 + .047 * math.cos(i * 1.257), .655, .29 + .047 * math.sin(i * 1.257)), axis='y', sides=6, mirror=True)
    m.repeat(first, (.225, .02, .02))
    # chin gun
    t = m.part('turret', 'turret', (0, .92, .20)); m.lathe('dark', [(0, -.11), (.07, -.09), (.105, -.02), (.105, .05)], (0, .92, .20), sides=12, part=t, smooth=50); g = m.part('gun', 'gun', (0, .94, .16), t, (1, 0, 0), .05)
    m.box('dark', (.13, .20, .12), (0, .98, .16), part=g, bevel=.014); first = m.count(); m.cyl('gun', .021, .40, (.030, 1.06, .18), axis='y', sides=7, part=g, mirror=True); m.repeat(first, (0, 0, -.045)); m.cyl('metal', .062, .035, (0, 1.40, .1575), axis='y', sides=10, part=g); m.cyl('metal', .058, .03, (0, 1.20, .1575), axis='y', sides=10, part=g)
    m.mark('muzzle', (0, 1.48, .16), g)
    for x in (.47, -.47, .695, -.695): m.mark('muzzle', (x, .70, .30))
    m.lathe('glass', [(.0, .05), (.035, .035), (.05, 0), (.05, -.03)], (0, 1.225, .40), axis=(-90, 0, 0), sides=10, smooth=60); antenna(m, (0, -.72, .80), .28); m.box('glow', (.03, .05, .02), (.535, -1.39, 1.005), mirror=True)
    m.mark('smoke', (.1, -.3, .9)); m.mark('smoke', (-.6, -.2, .7)); return done(m, 4)


def al_fighter():
    m = Model('al_fighter', PALETTE, 13); z = .36
    # fuselage: nose, cockpit, spine
    m.hull('paint', [(s * x, y, zz) for s in (-1, 1) for x, y, zz in ((.015, 1.50, .32), (.015, 1.50, .345), (.10, 1.10, .24), (.115, 1.10, .36), (.15, .60, .20), (.19, .60, .38), (.17, .10, .18), (.20, .10, .40))], bevel=.012)
    m.hull('paint', [(s * x, y, zz) for s in (-1, 1) for x, y, zz in ((.10, 1.08, .37), (.19, .55, .39), (.085, 1.02, .42), (.14, .55, .52), (.20, .06, .40), (.15, .06, .58), (.06, 1.16, .36))], bevel=.012)
    m.hull('glass', [(s * x, y, zz) for s in (-1, 1) for x, y, zz in ((.080, 1.00, .42), (.122, .78, .455), (.130, .46, .53), (.060, .84, .53), (.078, .66, .645), (.068, .44, .68), (.10, .36, .585))], bevel=.010); m.box('paint', (.17, .035, .03), (0, .66, .645), rot=(8, 0, 0), bevel=.006)
    m.hull('white', [(s * x, y, zz) for s in (-1, 1) for x, y, zz in ((.013, 1.515, .318), (.013, 1.515, .347), (.052, 1.30, .275), (.056, 1.30, .362))], bevel=.006); m.box('orange', (.125, .03, .03), (0, 1.27, .362), rot=(-7, 0, 0), bevel=.004); m.box('dark', (.05, .12, .02), (0, 1.17, .375), rot=(-7, 0, 0), bevel=.005)
    m.box('dark', (.03, .26, .035), (.128, .93, .405), rot=(0, 0, 14), mirror=True, bevel=.006)
    m.hull('plate', [(s * x, y, zz) for s in (-1, 1) for x, y, zz in ((.14, .40, .55), (.072, .40, .685), (.16, -.20, .56), (.10, -.10, .675), (.12, -.98, .50), (.055, -.98, .62))], bevel=.012)
    m.box('team', (.095, .52, .02), (0, .06, .690), rot=(1, 0, 0), bevel=.006); m.box('dark', (.10, .20, .03), (0, -.38, .655), rot=(3.5, 0, 0), bevel=.006); m.box('metal', (.075, .035, .035), (0, -.335, .660), rot=(3.5, 0, 0)); m.box('metal', (.075, .035, .035), (0, -.425, .655), rot=(3.5, 0, 0))
    m.hull('dark', [(s * x, y, zz) for s in (-1, 1) for x, y, zz in ((.010, -.58, .63), (.010, -.80, .62), (.008, -.72, .78), (.008, -.80, .78))])
    # intakes with white lips; engines
    m.hull('paint', [(x, y, zz) for x, y, zz in ((.17, .24, .20), (.42, .16, .22), (.17, .10, .56), (.38, .04, .54), (.14, -1.02, .22), (.42, -1.02, .24), (.12, -1.02, .54), (.38, -1.02, .52), (.45, -.4, .36))], mirror=True, bevel=.016)
    m.hull('white', [(x, y, zz) for x, y, zz in ((.165, .275, .195), (.440, .185, .215), (.165, .115, .580), (.400, .050, .560), (.165, .225, .195), (.440, .135, .215), (.165, .065, .580), (.400, .000, .560))], mirror=True, bevel=.010)
    panel(m, 'dark', (.297, .236, .235), (-1, .33, 0), (0, -.45, 1), [(-.100, 0), (.100, 0), (.090, .29), (-.090, .29)], .012, mirror=True); m.box('glow', (.11, .02, .025), (.285, .128, .495), rot=(0, 0, -18), mirror=True)
    e = (.262, -1.0, .375); m.lathe('dark', [(.150, 0), (.172, .03), (.160, .20), (.150, .21), (.118, .06), (0, .06)], e, axis=(90, 0, 0), sides=16, mirror=True, smooth=30); m.lathe('glow', [(.128, .13), (0, .13)], e, axis=(90, 0, 0), sides=16, mirror=True); hoop(m, 'orange', [(.166, .035), (.178, .045), (.174, .085), (.160, .085)], e, rot=(90, 0, 0), sides=16, mirror=True)
    first = m.count(); m.hull('metal', [(e[0] + x, e[1] - y, e[2] + q) for x, y, q in ((-.056, .19, .170), (.056, .19, .170), (-.036, .345, .128), (.036, .345, .128), (-.054, .19, .150), (.054, .19, .150), (-.034, .345, .112), (.034, .345, .112))], mirror=True, sym=False); around(m, first, [45 * i for i in range(1, 8)], (0, 1, 0), e)
    for s in (1, -1): m.mark('exhaust', (s * e[0], -1.38, e[2]), aim=(0, -1, 0))
    # lift fans behind the intakes, louvres over the engines
    fan(m, (.275, -.20, .553), .105, mirror=True, blades=6, speed=2.5, rim='plate', high=.035); m.slats('metal', (.19, .30, .03), (.270, -.60, .556), 5, frame='dark', mirror=True); m.box('orange', (.19, .025, .015), (.270, -.79, .548), mirror=True)
    # delta wing: white leading edge, painted field, team colour field, flaps with their hinges
    def wing(material, outline, low, high, **k): panel(m, material, (0, 0, z + low), (1, 0, -.045), (0, 1, 0), outline, high - low, mirror=True, **k)
    wing('dark', [(.36, .30), (.58, .08), (1.34, -.98), (1.34, -1.10), (1.10, -1.06), (.62, -1.04), (.36, -.98)], -.012, .032, bevel=.010)
    wing('plate', [(.40, .33), (.60, .13), (1.365, -.945), (1.300, -1.0), (.555, .015), (.40, .16)], -.022, .058, bevel=.009)
    wing('paint', [(.42, .11), (.545, -.03), (.775, -.345), (.775, -.70), (.42, -.70)], .03, .058, bevel=.007); wing('team', [(.805, -.385), (1.25, -.985), (1.25, -1.02), (.805, -.985)], .03, .062, bevel=.007); wing('paint', [(.42, -.73), (.775, -.73), (.775, -.985), (.62, -.985), (.42, -.90)], .03, .054, bevel=.007)
    wing('plate', [(.63, -1.03), (1.13, -1.045), (1.13, -1.17), (.63, -1.18)], -.002, .046, bevel=.008); m.box('orange', (.05, .11, .02), (.76, -1.05, .372), mirror=True, bevel=.004); m.box('orange', (.05, .11, .02), (1.00, -1.05, .362), mirror=True, bevel=.004)
    m.box('dark', (.20, .15, .016), (.60, -.50, .394), rot=(0, 2.6, 0), mirror=True, bevel=.004); m.box('glow', (.13, .022, .02), (1.02, -.505, .372), rot=(0, 2.6, -55), mirror=True)
    # canards
    panel(m, 'plate', (0, 0, .37), (1, 0, .10), (0, 1, 0), [(.17, .88), (.24, .88), (.60, .54), (.60, .44), (.17, .60)], .028, mirror=True, bevel=.006); panel(m, 'team', (0, 0, .394), (1, 0, .10), (0, 1, 0), [(.37, .73), (.565, .545), (.565, .475), (.37, .55)], .014, mirror=True, bevel=.004)
    # twin fins
    def fin(material, outline, out, thick, **k): panel(m, material, (.43 + out, 0, .46), (0, 1, 0), (.34, 0, 1), outline, thick, mirror=True, **k)
    fin('team', [(-.58, 0), (-.96, .44), (-1.24, .44), (-1.20, .10), (-1.10, 0)], .0, .038, bevel=.008); fin('plate', [(-.93, .42), (-1.01, .51), (-1.29, .51), (-1.27, .42)], -.007, .052, bevel=.008); fin('dark', [(-1.13, .05), (-1.17, .05), (-1.205, .39), (-1.165, .39)], -.003, .044); m.hull('deep', [(x, y, zz) for x, y, zz in ((.38, -.46, .50), (.38, -1.16, .50), (.49, -.58, .43), (.49, -1.16, .43), (.42, -.66, .57), (.45, -1.14, .57))], mirror=True, bevel=.010)
    m.box('glow', (.022, .07, .035), (.622, -1.21, .965), mirror=True)
    # missiles at the wing tips and under the wings
    first = m.count(); x, y, zz = 1.36, -1.12, .315; m.lathe('white', [(.044, 0), (.050, .02), (.050, .66), (.040, .74)], (x, y, zz), axis='y', sides=9, mirror=True, smooth=40); m.lathe('orange', [(.044, .728), (.025, .82), (.0, .86)], (x, y, zz), axis='y', sides=9, mirror=True, smooth=50); m.cyl('dark', .052, .035, (x, y + .60, zz), axis='y', sides=9, mirror=True)
    m.box('deep', (.20, .12, .016), (x, y + .08, zz), mirror=True); m.box('deep', (.016, .12, .20), (x, y + .08, zz), mirror=True); m.box('deep', (.15, .08, .014), (x, y + .50, zz), mirror=True); m.box('dark', (.05, .34, .04), (x - .03, y + .30, zz + .035), mirror=True, bevel=.006)
    m.repeat(first, (-.40, .40, -.035))
    for x, y in ((1.36, -.24), (-1.36, -.24), (.96, .16), (-.96, .16)): m.mark('muzzle', (x, y, .32))
    # short feet
    m.box('dark', (.08, .12, .24), (0, .85, .12)); m.box('dark', (.10, .14, .24), (.34, -.55, .12), mirror=True)
    m.mark('smoke', (0, -.6, .6)); m.mark('smoke', (.6, -.6, .4)); return done(m, 4)


# ---- buildings

def al_hq():
    m = Model('al_hq', PALETTE, 5)
    # foundation with markings
    m.plate('concrete', [(2.78, 2.2), (2.2, 2.78), (-2.2, 2.78), (-2.78, 2.2), (-2.78, -2.2), (-2.2, -2.78), (2.2, -2.78), (2.78, -2.2)], 0, .16, .05, bevel=.02)
    m.box('orange', (.05, 3.5, .012), (2.44, 0, .164), mirror=True); m.box('orange', (1.4, .05, .012), (1.55, 2.44, .164), mirror=True); m.box('orange', (3.5, .05, .012), (0, -2.44, .164))
    m.slats('metal', (.62, .5, .03), (2.0, -2.02, .175), 6, frame='dark', mirror=True); m.slats('metal', (.5, .34, .03), (1.95, 2.05, .175), 4, frame='dark', mirror=True)
    for y in (-1.1, 1.1): m.box('dark', (.10, .5, .06), (2.62, y, .19), mirror=True, bevel=.01); m.box('glow', (.04, .40, .03), (2.63, y, .222), mirror=True)
    # lower storey: a dark core with a plate on every wall
    m.plate('dark', octagon(1.80), .16, 1.24)
    for a, mat in ((0, 'paint'), (45, 'plate'), (-45, 'plate')):
        f = facing(a); m.hull(mat, slab(f, .70, (1.80, .16), (1.80, 1.10), .24, .66) + [f(u, 2.10, .16) for u in (-.70, .70)], mirror=True, bevel=.03)
        m.box('dark', (.05, .62, .16), f(0, 2.015, .98), rot=(0, 0, a), mirror=True, bevel=.01); m.box('glow', (.05, .16, .05), f(-.16, 2.04, .985), rot=(0, 0, a), mirror=True)
        m.bolts('metal', [f(u, 2.07, z) for u in (-.58, .58) for z in (.32, .82)], .026, up=f(0, 1, .1), mirror=True)
    f = facing(0)
    for i in range(5): m.box('dark', (.04, .07, .36), f(-.28 + i * .14, 2.075, .54), rot=(0, 5, 0), mirror=True)
    for a in (45, -45): m.hull('team', slab(facing(a), .40, (2.055, .34), (2.035, .80), .035), mirror=True, bevel=.01)
    m.hull('paint', slab(facing(-90), .70, (1.80, .16), (1.80, 1.10), .24, .66), bevel=.03); m.box('dark', (.9, .05, .62), (0, -2.05, .55), bevel=.02)
    for i in range(4): m.box('metal', (.78, .05, .05), (0, -2.08, .36 + i * .13), bevel=.008)
    # gate and ramp
    m.hull('plate', [(s * .72, y, z) for s in (-1, 1) for y, z in ((1.7, .16), (2.24, .16), (2.12, 1.16), (1.7, 1.16))], bevel=.035); m.box('dark', (.92, .10, .80), (0, 2.17, .60), rot=(6, 0, 0), bevel=.01)
    d = m.part('gate', 'door', (0, 2.2, .6), axis=(0, 0, 1), value=.62); m.box('metal', (.84, .05, .74), (0, 2.205, .58), rot=(6, 0, 0), part=d, bevel=.012)
    for z in (.36, .58, .80): m.box('dark', (.80, .03, .035), (0, 2.235 - (z - .58) * .1, z), rot=(6, 0, 0), part=d)
    m.box('glow', (.72, .05, .04), (0, 2.175, 1.05), rot=(6, 0, 0)); m.hull('team', [(s * .40, y, z) for s in (-1, 1) for y, z in ((2.22, .30), (2.22, .16), (2.74, .175), (2.74, .16))], bevel=.008)
    for y in (2.32, 2.44, 2.56, 2.68): m.box('dark', (.70, .025, .02), (0, y, .305 - (y - 2.22) * .25), rot=(-14, 0, 0))
    m.hull('orange', [(x, y, z) for x in (.42, .50) for y, z in ((2.22, .36), (2.22, .16), (2.76, .22), (2.76, .16))], mirror=True, bevel=.01)
    # gallery
    m.plate('dark', octagon(1.96), 1.12, 1.24); m.plate('paint', octagon(2.16), 1.20, 1.62, .12, bevel=.035); m.plate('dark', octagon(1.92), 1.61, 1.635)
    first = m.count(); f = facing(22.5); m.hull('plate', [f(u, o, z) for u, o in ((-.17, 2.30), (.17, 2.30), (-.17, 2.1), (.17, 2.1)) for z in (1.17, 1.44)] + [f(u, o, 1.655) for u in (-.15, .15) for o in (2.0, 2.18)], mirror=True, bevel=.02)
    m.repeat(first, turns=(45, -45, -90))
    for a in (0, 45, -45): m.box('glow', (.03, .50, .045), facing(a)(0, 2.125, 1.40), rot=(0, 14, a), mirror=True)
    for x in (-.32, .32): m.box('glow', (.42, .03, .045), (x, 2.125, 1.40), rot=(14, 0, 0), sym=False)
    for a in (90, -45, -90): m.hull('team', [facing(a)(u, o, z) for u, o in ((-.63, 1.87), (.63, 1.87), (-.52, 1.58), (.52, 1.58)) for z in (1.625, 1.665)], mirror=a == -45, bevel=.010)
    m.slats('metal', (.30, .60, .05), (1.72, 0, 1.655), 6, frame='dark', mirror=True); m.box('paint', (.34, .30, .22), (1.25, 1.25, 1.74), rot=(0, 0, 45), bevel=.02, mirror=True); m.box('dark', (.26, .22, .02), (1.25, 1.25, 1.86), rot=(0, 0, 45), mirror=True)
    # control room with leaning windows
    m.plate('dark', octagon(1.46), 1.62, 2.52, .30)
    for a in (0, 45, -45, 90, -90):
        k = dict(mirror=True) if abs(a) < 90 else {}; m.hull('glass', slab(facing(a), .47, (1.445, 1.76), (1.205, 2.42), .035, .37), **k)
        m.hull('glow', slab(facing(a), .42, (1.452, 1.80), (1.433, 1.85), .04), **k)
    first = m.count(); f = facing(22.5); m.hull('plate', [f(u, o, z) for u in (-.085, .085) for o, z in ((1.50, 1.62), (1.64, 1.62), (1.22, 2.50), (1.34, 2.50))], mirror=True, bevel=.02)
    m.repeat(first, turns=(45, -45, -90))
    # roof
    m.plate('plate', octagon(1.33), 2.48, 2.70, .06, bevel=.03); m.plate('dark', octagon(1.10), 2.69, 2.715)
    for a in (0, 45, -45): m.hull('team', [facing(a)(u, o, z) for u, o in ((-.36, 1.05), (.36, 1.05), (-.24, .68), (.24, .68)) for z in (2.70, 2.745)], mirror=True, bevel=.01)
    m.box('paint', (.42, .34, .22), (0, .78, 2.80), bevel=.025); m.box('dark', (.30, .22, .02), (0, .78, 2.915)); m.box('metal', (.62, .30, .12), (0, -.80, 2.76), bevel=.02)
    m.cyl('dark', .46, .10, (0, 0, 2.70), sides=16, bevel=.02); m.cyl('metal', .30, .16, (0, 0, 2.79), sides=14, bevel=.03)
    t = m.part('dish', 'spin', (0, 0, 2.95), value=.05); m.cyl('dark', .10, .34, (0, 0, 2.94), sides=10, part=t); m.box('dark', (.44, .10, .12), (0, 0, 3.18), part=t, bevel=.02)
    m.lathe('sheet', [(.02, -.10), (.30, -.04), (.52, .10), (.62, .22), (.59, .23), (.49, .13), (.28, .01), (.0, -.05)], (0, .12, 3.36), rot=(-52, 0, 0), sides=24, part=t, smooth=50)
    m.tube('metal', [(0, .12, 3.38), (0, .50, 3.68)], .018, sides=6, part=t); m.cyl('orange', .05, .10, (0, .46, 3.65), rot=(-52, 0, 0), sides=8, part=t)
    antenna(m, (-.78, -.55, 2.72), 1.05); antenna(m, (.70, -.62, 2.72), .65); m.box('glow', (.05, .05, .05), (-.78, -.55, 3.80), sym=False)
    # pipes and stores on the ground
    m.tube('metal', [(1.98, -1.20, .24), (2.30, -1.20, .24), (2.30, -.3, .24)], .05, mirror=True, sides=8)
    for x, y, h in ((2.30, .55, .30), (2.30, .86, .30), (2.02, .86, .22)): m.box('plate', (.24, .26, h), (x, y, .16 + h / 2), bevel=.018, mirror=True); m.box('dark', (.25, .03, h + .01), (x, y, .16 + h / 2), mirror=True)
    m.mark('exit', (0, 3.3, 0)); m.mark('smoke', (.9, .9, 1.8)); m.mark('smoke', (-1.0, -.5, 1.8)); m.mark('smoke', (0, -.8, 2.8)); m.mark('lamp', (0, 2.6, 1.1)); return done(m)


def al_barracks():
    m = Model('al_barracks', PALETTE, 11); base(m, 1.9, 1.9, .42, even=False)
    # hall: dark core, white frames, plates leaning between them
    m.prism('dark', [(-1.60, .14), (-1.60, .74), (-1.14, 1.26), (-.34, 1.26), (.12, .74), (.12, .14)], 1.46)
    for x in (.60, 1.50): m.prism('plate', [(-1.76, .14), (-1.72, .80), (-1.20, 1.40), (-.28, 1.40), (.24, .80), (.30, .14)], .065, x=x, mirror=True, bevel=.022)
    panel(m, 'paint', (1.565, 0, 0), (0, 1, 0), (0, 0, 1), [(-1.60, .22), (-1.60, .76), (-1.15, 1.28), (-.33, 1.28), (.12, .76), (.16, .22)], .05, .015, mirror=True, bevel=.010)
    k = dict(shift=1.05, mirror=True, bevel=.016)
    clad(m, 'team', 90, (.110, .752), (-.325, 1.243), .36, .085, .07, **k)
    for s in (.13, .25): panel(m, 'plate', (1.05, .110 + .066 - s * .663, .752 + .056 + s * .749), (-1, 0, 0), (0, -.435, .491), [(.17, -.10), (.17, -.045), (0, .055), (-.17, -.045), (-.17, -.10), (0, 0)], .012, mirror=True)
    clad(m, 'paint', -90, (1.590, .752), (1.155, 1.243), .36, .085, .07, **k); clad(m, 'paint', -90, (1.590, .752), (1.155, 1.243), .49, .085, .07, bevel=.016)
    clad(m, 'paint', 90, (.12, .15), (.12, .71), .36, .12, .06, **k); clad(m, 'paint', -90, (1.60, .15), (1.60, .71), .36, .12, .06, **k); clad(m, 'deep', -90, (1.60, .15), (1.60, .71), .49, .10, .06, bevel=.016)
    m.box('dark', (.54, .04, .15), (1.05, .245, .50), mirror=True, bevel=.01); m.box('glow', (.44, .02, .05), (1.05, .262, .50), mirror=True)
    for i in range(4): m.box('dark', (.08, .04, .34), (.84 + i * .14, -1.725, .44), mirror=True)
    m.plate('paint', rect(.72, .78, .09, at=(1.05, -.74)), 1.25, 1.33, .02, mirror=True, bevel=.016); fan(m, (1.05, -.86, 1.33), .20, mirror=True, rim='plate'); m.slats('metal', (.50, .20, .035), (1.05, -.49, 1.345), 5, frame='dark', mirror=True)
    # doors and machines on the ends
    m.box('dark', (.04, .40, .52), (1.62, -.42, .42), mirror=True, bevel=.012); m.box('metal', (.04, .32, .46), (1.635, -.42, .39), mirror=True, bevel=.010); m.box('glow', (.05, .22, .03), (1.63, -.42, .72), mirror=True)
    m.box('deep', (.20, .46, .34), (1.71, -1.10, .31), mirror=True, bevel=.02); m.slats('metal', (.13, .38, .03), (1.71, -1.10, .485), 6, frame='dark', mirror=True); m.box('team', (.03, .56, .20), (1.622, -.98, .82), mirror=True, bevel=.006)
    # guard room on the roof
    m.hull('paint', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.47, -1.13, 1.24), (.47, -.21, 1.24), (.36, -1.04, 1.66), (.36, -.46, 1.66))], bevel=.022)
    clad(m, 'glass', 90, (-.232, 1.315), (-.425, 1.605), .385, .016, half2=.315); clad(m, 'glow', 90, (-.225, 1.325), (-.250, 1.362), .35, .02); clad(m, 'glass', 0, (.452, 1.33), (.382, 1.60), .27, .016, shift=-.76, half2=.21, mirror=True)
    m.plate('plate', rect(.76, .62, .09, at=(0, -.75)), 1.65, 1.70, .015, bevel=.012); m.plate('team', rect(.58, .44, .07, at=(0, -.75)), 1.695, 1.72, bevel=.008); antenna(m, (.42, -1.06, 1.42), .58); antenna(m, (-.42, -1.06, 1.42), .40)
    # armoured entrance
    m.prism('plate', [(.10, .14), (1.10, .14), (1.02, 1.00), (.66, 1.38), (-.30, 1.38), (-.30, 1.20), (.10, .74)], .10, x=.545, mirror=True, bevel=.030)
    panel(m, 'paint', (.645, 0, 0), (0, 1, 0), (0, 0, 1), [(.30, .20), (1.01, .20), (.945, .96), (.63, 1.29), (.36, 1.29), (.36, .86), (.30, .80)], .035, .012, mirror=True, bevel=.008); m.box('orange', (.03, .10, .035), (.683, .78, .92), mirror=True); m.box('orange', (.03, .10, .035), (.683, .78, .85), mirror=True)
    m.box('dark', (.92, .04, .90), (0, .56, .60)); m.box('floor', (.92, .56, .05), (0, .82, .165)); m.box('glow', (.60, .06, .03), (0, .66, 1.00))
    clad(m, 'paint', 90, (1.005, 1.04), (.655, 1.40), .44, .05, bevel=.014); clad(m, 'team', 90, (.99, 1.105), (.725, 1.378), .32, .075, .05, bevel=.008); m.box('paint', (.90, .96, .06), (0, .18, 1.375), bevel=.014)
    m.box('dark', (.92, .14, .15), (0, 1.0, .99), bevel=.018); m.box('glow', (.62, .03, .045), (0, 1.075, .985)); m.slats('metal', (.46, .34, .035), (0, .30, 1.415), 6, frame='dark')
    d = m.part('gate', 'door', (0, .95, .56), axis=(0, 0, -1), value=.86); m.box('metal', (.88, .05, .78), (0, .95, .56), part=d, bevel=.012)
    for z in (.34, .56, .78): m.box('dark', (.84, .03, .04), (0, .982, z), part=d)
    m.box('orange', (.84, .03, .035), (0, .982, .21), part=d)
    m.hull('team', [(s * .42, y, z) for s in (-1, 1) for y, z in ((1.05, .20), (1.05, .14), (1.70, .155), (1.70, .14))], bevel=.006)
    for y in (1.16, 1.29, 1.42, 1.55): m.box('dark', (.74, .03, .02), (0, y, .200 - (y - 1.05) * .07), rot=(-4, 0, 0))
    m.hull('orange', [(x, y, z) for x in (.44, .52) for y, z in ((1.08, .28), (1.08, .14), (1.72, .19), (1.72, .14))], mirror=True, bevel=.012)
    # flag
    m.plate('paint', ring(.22), .14, .22, .03, at=(1.28, 1.18, 0), bevel=.014); m.plate('dark', ring(.12), .22, .27, .02, at=(1.28, 1.18, 0)); m.cyl('metal', .024, 1.84, (1.28, 1.18, .26), sides=7); m.cyl('orange', .036, .05, (1.28, 1.18, 2.08), sides=8, bevel=.01)
    f = m.part('flag', 'sway', (1.28, 1.18, 1.8), value=10); n = 7; wave = lambda i: .035 * math.sin(i * 1.15) * min(1, i / 2)
    verts = [(1.305 + i * .078, 1.18 + wave(i) + t, z - .010 * i) for t in (-.006, .006) for z in (1.72, 2.05) for i in range(n)]
    m.mesh('team', verts, [[i, i + 1, n + i + 1, n + i] for i in range(n - 1)] + [[2 * n + i, 3 * n + i, 3 * n + i + 1, 2 * n + i + 1] for i in range(n - 1)] + [[0, n, 3 * n, 2 * n], [n - 1, 3 * n - 1, 4 * n - 1, 2 * n - 1]] + [[a + i, 2 * n + a + i, 2 * n + a + i + 1, a + i + 1] for a in (0, n) for i in range(n - 1)], part=f, smooth=70)
    # training yard
    c = (-1.24, 1.06); m.plate('sand', rect(.84, 1.02, .05, at=c), .14, .165); m.box('orange', (.05, 1.30, .010), (1.72, 1.02, .144), sym=False); m.box('orange', (.62, .05, .010), (1.30, 1.74, .144), sym=False)
    for x, y, w, d in ((0, .54, .98, .07), (0, -.54, .98, .07), (.455, 0, .07, 1.02), (-.455, 0, .07, 1.02)): m.box('deep', (w, d, .07), (c[0] + x, c[1] + y, .175), bevel=.014)
    for x, y, a in ((-1.46, 1.34, 12), (-1.10, 1.30, -8)):
        m.box('dark', (.05, .05, .20), (x, y, .24), rot=(0, 0, a), sym=False); m.cyl('white', .125, .03, (x, y + .03, .42), axis='y', rot=(18, 0, a), sides=12); m.cyl('orange', .07, .036, (x, y + .03, .42), axis='y', rot=(18, 0, a), sides=10); m.cyl('dark', .03, .042, (x, y + .03, .42), axis='y', rot=(18, 0, a), sides=8)
    m.box('paint', (.62, .06, .22), (-1.24, .84, .26), rot=(-8, 0, 0), bevel=.012); m.box('orange', (.62, .07, .03), (-1.24, .825, .375), rot=(-8, 0, 0))
    for x in (.0, .24): crate(m, (.98 + x, .52, .14), (.20, .26, .20))
    crate(m, (1.05, .50, .34), (.24, .22, .15), 'paint', 14); crate(m, (1.62, .62, .14), (.26, .20, .20), 'plate', 80)
    m.mark('exit', (0, 2.7, 0)); m.mark('smoke', (1.0, -.7, 1.4)); m.mark('smoke', (-.9, -.6, 1.4)); m.mark('smoke', (0, .5, 1.4)); m.mark('lamp', (0, 1.5, .9)); return done(m)


def al_turret():
    m = Model('al_turret', PALETTE, 14); bastion(m, .76, .38, ('deep', 'paint'))
    t = m.part('turret', 'turret', (0, 0, .41)); m.cyl('gun', .46, .06, (0, 0, .40), sides=20, part=t, bevel=.01); m.plate('dark', [(.54, .16), (.34, .36), (-.34, .36), (-.54, .16), (-.58, -.34), (-.42, -.62), (.42, -.62), (.58, -.34)], .45, .54, part=t, bevel=.012)
    # two armoured cheeks with one large white shield each
    m.hull('paint', [(x, y, z) for x, y, z in ((.345, .33, .52), (.47, .27, .52), (.63, .02, .52), (.63, -.36, .52), (.47, -.62, .52), (.345, -.64, .52), (.345, .16, 1.04), (.40, .12, 1.04), (.50, -.06, 1.02), (.50, -.36, 1.02), (.41, -.50, 1.02), (.345, -.52, 1.04))], part=t, mirror=True, bevel=.020)
    m.plate('team', [(.360, .125), (.400, .095), (.482, -.065), (.482, -.350), (.402, -.480), (.360, -.495)], 1.020, 1.060, .008, part=t, mirror=True, bevel=.008)
    wall(m, 'plate', (.69, .02), (.40, .400), .50, .94, .055, .08, .14, part=t, mirror=True, bevel=.014); wall(m, 'paint', (.675, -.42), (.675, -.03), .50, .82, .035, .06, .07, part=t, mirror=True, bevel=.012)
    for y in (-.17, -.28): m.box('orange', (.014, .055, .11), (.688, y, .65), rot=(0, -11, 0), part=t, mirror=True)
    # hood behind the guns, ammunition box at the back
    m.hull('deep', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.35, -.18, .52), (.35, -.62, .52), (.35, -.25, 1.04), (.35, -.54, 1.04), (.27, -.30, 1.12), (.27, -.50, 1.12))], part=t, bevel=.018); m.slats('metal', (.44, .15, .035), (0, -.40, 1.13), 5, frame='dark', part=t)
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.34, -.62, .56), (.34, -.80, .60), (.34, -.60, .92), (.34, -.76, .88), (.27, -.61, .97), (.27, -.73, .94))], part=t, bevel=.020); m.box('dark', (.48, .03, .16), (0, -.795, .74), rot=(-6, 0, 0), part=t, bevel=.008); m.box('orange', (.34, .02, .035), (0, -.812, .71), rot=(-6, 0, 0), part=t)
    # sight and antenna
    m.box('dark', (.14, .16, .06), (-.425, -.20, 1.075), part=t, sym=False, bevel=.010); m.hull('plate', [(x, y, z) for x, y, z in ((-.50, -.10, 1.10), (-.35, -.10, 1.10), (-.50, -.29, 1.10), (-.35, -.29, 1.10), (-.485, -.12, 1.24), (-.365, -.12, 1.24), (-.485, -.26, 1.24), (-.365, -.26, 1.24))], part=t, sym=False, bevel=.014); m.box('glow', (.09, .02, .05), (-.425, -.100, 1.18), rot=(8, 0, 0), part=t, sym=False); antenna(m, (.425, -.40, 1.05), .34, t)
    # the guns sit in a drum that closes the gap at every angle; only the barrels recoil
    p = (0, -.03, .76); c = m.part('cradle', 'gun', p, t, (1, 0, 0), 0.); m.cyl('team', .250, .67, (-.335, p[1], p[2]), axis='x', sides=18, part=c, bevel=.012); m.cyl('plate', .264, .10, (-.05, p[1], p[2]), axis='x', sides=18, part=c, bevel=.010); m.cyl('dark', .172, .10, (.185, p[1] + .19, p[2]), axis='y', sides=14, part=c, mirror=True, bevel=.012)
    g = m.part('gun', 'gun', p, t, (1, 0, 0), .16); k = dict(axis='y', sides=14, part=g, mirror=True); m.lathe('gun', [(.108, 0), (.108, .16), (.096, .92), (.134, .95), (.146, .99), (.146, 1.20), (.124, 1.23), (.080, 1.23), (.074, 1.08)], (.185, .20, .76), **k)
    m.lathe('white', [(.126, 0), (.146, .016), (.142, .30), (.128, .315)], (.185, .275, .76), **k); m.lathe('white', [(.116, 0), (.130, .014), (.125, .33), (.112, .345)], (.185, .650, .76), **k); m.cyl('orange', .138, .045, (.185, .598, .76), bevel=.008, **k); m.cyl('orange', .122, .040, (.185, 1.005, .76), bevel=.006, **k)
    for y in (1.215, 1.285): m.cyl('dark', .152, .028, (.185, y, .76), **k)
    m.mark('muzzle', (.185, 1.45, .76), g); m.mark('muzzle', (-.185, 1.45, .76), g); m.mark('smoke', (0, -.4, 1.1)); return done(m)


def al_aaturret():
    m = Model('al_aaturret', PALETTE, 15); bastion(m, .76, .36, ('paint', 'plate'))
    t = m.part('turret', 'turret', (0, 0, .39)); m.cyl('gun', .42, .06, (0, 0, .38), sides=20, part=t, bevel=.01)
    # column with the control unit between the boxes
    m.hull('paint', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.235, .32, .43), (.235, -.40, .43), (.235, .28, .56), (.235, -.36, .56), (.155, .17, .86), (.155, -.26, .86))], part=t, bevel=.020); wall(m, 'plate', (.31, .36), (-.31, .36), .43, .70, .045, .08, .13, part=t, bevel=.014); m.box('dark', (.26, .02, .07), (0, .338, .58), rot=(25, 0, 0), part=t, bevel=.006); m.box('glow', (.20, .02, .035), (0, .350, .585), rot=(25, 0, 0), part=t)
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.165, .16, .84), (.165, -.24, .84), (.165, .12, 1.08), (.165, -.24, 1.12), (.125, .06, 1.20), (.125, -.20, 1.22))], part=t, bevel=.020); panel(m, 'glass', (0, .152, .90), (-1, 0, 0), (0, -.055, .20), [(-.115, 0), (.115, 0), (.105, .18), (-.105, .18)], .014, part=t); m.box('team', (.17, .20, .03), (0, -.07, 1.222), rot=(4, 0, 0), part=t, bevel=.006)
    m.cyl('metal', .085, .50, (-.25, -.02, .98), axis='x', sides=12, part=t)
    # turning radar at the back
    m.hull('dark', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.10, -.20, .60), (.10, -.44, .66), (.07, -.24, 1.24), (.07, -.38, 1.24))], part=t, bevel=.014); m.cyl('metal', .035, .16, (0, -.31, 1.22), sides=8, part=t); scanner(m, (0, -.31, 1.47), t, .30, .21, .4)
    # two large boxes with four missiles each, held by the axle
    p = (0, -.02, .98); g = m.part('gun', 'gun', p, t, (1, 0, 0), .05); x, z = .485, .98; box = lambda r, c: [(r, -r + c), (r, r - c), (r - c, r), (-r + c, r), (-r, r - c), (-r, -r + c), (-r + c, -r), (r - c, -r)]
    def sleeve(mat, r, y0, y1, c=.05, hole=0., **k):
        """A box with cut edges along y around the middle of the missiles, with a square hole if wanted."""
        a = box(r, c); b = box(hole, c * hole / r) if hole else None; loop = lambda q, y: [(x + u, y, z + v) for u, v in q]; n = len(a)
        if not b: return m.mesh(mat, loop(a, y0) + loop(a, y1), [list(range(n)), list(range(n, 2 * n))[::-1]] + [[i, i + n, (i + 1) % n + n, (i + 1) % n] for i in range(n)], part=g, mirror=True, **k)
        rows = loop(a, y0) + loop(a, y1) + loop(b, y1) + loop(b, y0); return m.mesh(mat, rows, [[q * n + i, q * n + (i + 1) % n, (q + 1) % 4 * n + (i + 1) % n, (q + 1) % 4 * n + i] for q in range(4) for i in range(n)], part=g, mirror=True, **k)
    sleeve('dark', .205, -.42, .30, .03); sleeve('plate', .240, .235, .395, .055, .185, bevel=.012); sleeve('plate', .240, -.50, -.385, .055, .185, bevel=.012)
    for a, y0, y1, mat in ((0, -.36, -.095, 'paint'), (0, -.055, .210, 'paint'), (180, -.36, -.095, 'paint'), (180, -.055, .210, 'paint')):
        s = 1 if a == 0 else -1; panel(m, mat, (x + s * .200, 0, z), (0, s, 0), (0, 0, 1), [(s * y0, -.15), (s * y1, -.15), (s * y1, .15), (s * y0, .15)], .036, .010, part=g, mirror=True, bevel=.010)
    m.box('team', (.33, .50, .040), (x, -.075, z + .215), part=g, mirror=True, bevel=.012); m.box('dark', (.10, .22, .02), (x, -.14, z + .238), part=g, mirror=True, bevel=.005); m.box('orange', (.24, .035, .012), (x, .115, z + .238), part=g, mirror=True)
    for dx, dz in ((.092, .092), (-.092, .092), (.092, -.092), (-.092, -.092)): m.cyl('gun', .062, .03, (x + dx, -.445, z + dz), axis='y', sides=10, part=g, mirror=True)
    first = m.count(); at = (x + .092, -.05, z + .092); m.lathe('white', [(.078, .20), (.078, .50), (.064, .57)], at, axis='y', sides=12, part=g, mirror=True, smooth=40); m.lathe('orange', [(.068, .560), (.044, .66), (.018, .715), (0, .725)], at, axis='y', sides=12, part=g, mirror=True, smooth=50); m.cyl('dark', .081, .03, V(at) + V((0, .475, 0)), axis='y', sides=12, part=g, mirror=True); last = m.count()
    for dx, dz in ((-.184, 0), (0, -.184), (-.184, -.184)): m.repeat(first, (dx, 0, dz), last=last)
    for dz in (.092, -.092):
        for dx in (.092, -.092):
            for s in (1, -1): m.mark('muzzle', (s * (x + dx), .70, z + dz), g)
    m.mark('smoke', (0, -.3, 1.0)); return done(m)


def al_beam():
    m = Model('al_beam', PALETTE, 16)
    m.plate('concrete', ring(1.05), 0, .13, .04, bevel=.016); m.plate('dark', ring(.62), .12, 2.42, .20)
    # four leaning pylons, armour between them at the foot
    first = m.count(); p = [(.90, .13, .19), (.80, .60, .17), (.545, 1.75, .125), (.50, 2.36, .115)]; f = facing(45)
    m.loft('plate', [[f(a * w * q, o - d, z) for a, d, q in ((-1, .0, .6), (1, .0, .6), (1, .06, 1), (1, .26, 1), (-1, .26, 1), (-1, .06, 1))] for o, z, w in p], mirror=True, bevel=.018, smooth=20)
    clad(m, 'paint', 45, (.82, .66), (.575, 1.66), .105, .045, .03, half2=.075, mirror=True, bevel=.010); m.box('dark', (.05, .16, .10), f(0, .875, .36), rot=(0, -12, 45), mirror=True, bevel=.01); m.box('glow', (.04, .09, .035), f(0, .895, .36), rot=(0, -12, 45), mirror=True); m.repeat(first, turns=(-90,))
    for a in (90, 0, -90):
        k = dict(mirror=a == 0); clad(m, 'deep', a, (.68, .13), (.60, .78), .22, .06, .07, bevel=.014, half2=.17, **k); clad(m, 'team', a, (.585, .92), (.505, 1.52), .135, .035, .05, half2=.11, bevel=.010, **k)
        clad(m, 'glow', a, (.55, 1.60), (.475, 2.24), .030, .03, **k); m.box('metal', (.04, .34, .05), facing(a)(0, .62, .85), rot=(0, 0, a), bevel=.01, **k)
        for u in (-.09, .09): m.tube('dark', [facing(a)(u, .57, 1.50), facing(a)(u, .50, 2.05), facing(a)(u * 1.6, .47, 2.36)], .030, sides=6, sym=False) if a else m.tube('dark', [facing(a)(u, .57, 1.50), facing(a)(u, .50, 2.05), facing(a)(u * 1.6, .47, 2.36)], .030, sides=6, mirror=True)
    m.box('dark', (.34, .05, .44), (0, .765, .36), rot=(7, 0, 0), bevel=.014); m.box('metal', (.26, .05, .38), (0, .78, .35), rot=(7, 0, 0), bevel=.010); m.box('glow', (.20, .03, .03), (0, .78, .63), rot=(7, 0, 0))
    m.plate('plate', ring(.60), 2.32, 2.42, -.02, bevel=.016); m.plate('deep', ring(.55), 2.42, 2.50, .05, bevel=.012)
    # head
    t = m.part('turret', 'turret', (0, 0, 2.5)); m.cyl('dark', .36, .07, (0, 0, 2.49), sides=20, part=t, bevel=.012); m.lathe('gun', [(.30, 2.56), (.30, 2.62), (.20, 2.70), (.13, 2.72), (.11, 2.80), (0, 2.80)], sides=16, part=t, smooth=25); hoop(m, 'glow', [(.235, 2.65), (.265, 2.64), (.265, 2.665), (.235, 2.68)], sides=16, part=t)
    first = m.count(); c = V((math.sqrt(.5), math.sqrt(.5), 0)); n = V((c.y, -c.x, 0))
    panel(m, 'dark', -n * .035, c, (0, 0, 1), [(.20, 2.54), (.40, 2.54), (.66, 2.92), (.58, 3.26), (.36, 3.60), (.31, 3.58), (.43, 3.22), (.46, 2.98), (.28, 2.74)], .07, part=t, mirror=True, bevel=.010)
    clad(m, 'plate', 45, (.42, 2.55), (.700, 2.95), .140, .045, .05, half2=.135, part=t, mirror=True, bevel=.010); clad(m, 'team', 45, (.700, 2.98), (.375, 3.62), .135, .045, .045, half2=.055, part=t, mirror=True, bevel=.010); clad(m, 'glow', 45, (.452, 3.00), (.435, 3.18), .018, -.02, part=t, mirror=True); m.repeat(first, turns=(-90,))
    # emitter: a floating crystal in a turning ring
    q = m.part('emitter', 'float', (0, 0, 3.04), t, value=.035); m.crystal('glow', (0, 0, 2.82), (0, 0, 3.29), .165, sides=8, neck=.25, wide=.42, part=q, sym=False)
    r = m.part('ring', 'spin', (0, 0, 3.04), t, value=.35); hoop(m, 'metal', [(.215, 3.02), (.245, 3.015), (.255, 3.04), (.245, 3.065), (.215, 3.06)], sides=18, part=r, sym=False, smooth=40)
    for a in (0, 120, 240): m.box('white', (.07, .10, .085), facing(a)(0, .24, 3.04), rot=(0, 0, a), part=r, sym=False, bevel=.010)
    m.mark('muzzle', (0, .30, 3.04), t); m.mark('smoke', (.3, .3, 2.4)); m.mark('lamp', (0, .9, .8)); return done(m)


def al_power():
    m = Model('al_power', PALETTE, 21); base(m, 1.6, 1.6, .38); y0 = .24; k0 = dict(at=(0, y0, 0))
    # octagonal foot of the reactor
    m.plate('dark', ring(1.02), .13, .60, **k0)
    for a, mat in ((90, 'plate'), (45, 'paint'), (0, 'plate'), (-45, 'paint'), (-90, 'plate')):
        k = dict(mirror=abs(a) < 90, **k0); clad(m, mat, a, (.975, .13), (.925, .60), .365, .07, .07, half2=.335, bevel=.018, **k)
        if a in (45, -45): clad(m, 'team', a, (1.040, .22), (1.012, .48), .24, .022, .05, bevel=.006, **k)
        if a == 0: m.box('dark', (.05, .44, .20), facing(0)(y0, 1.03, .34), rot=(0, -6, 0), mirror=True, bevel=.012); m.box('glow', (.04, .34, .04), facing(0)(y0, 1.05, .40), rot=(0, -6, 0), mirror=True)
    m.plate('deep', ring(1.0), .58, .64, .03, bevel=.014, **k0)
    # dome: glowing seam between two rows of curved plates
    dome = lambda r, e: (r * math.cos(math.radians(e)), .60 + r * .98 * math.sin(math.radians(e))); m.lathe('dark', [dome(.80, e) for e in (0, 18, 36, 52, 68)], sides=24, smooth=60, **k0)
    hoop(m, 'glow', [dome(.80, 35), dome(.845, 36), dome(.845, 41), dome(.80, 42)], sides=24, smooth=60, **k0)
    for e, mats in (((2, 12, 23, 33), ('paint', 'team')), ((44, 52, 60, 67), ('plate', 'plate'))):
        for j in (0, 1):
            first = m.count(); a = 0 if j else 45; shell(m, mats[j], [dome(.865, q) for q in e], a - 20.5, a + 20.5, .05, 4, smooth=50, bevel=.010, sym=False, **k0); m.repeat(first, turns=(90, 180, 270), about=(0, y0, 0))
    hoop(m, 'dark', [(.24, 1.36), (.37, 1.34), (.37, 1.42), (.24, 1.44)], sides=20, **k0); fan(m, (0, y0, 1.42), .245, blades=11, speed=.22, rim='white', high=.12, floor='glow', blade='gun')
    # cooling towers
    t = (1.00, -.96, 0); k = dict(at=t, mirror=True, sym=False); m.lathe('sheet', [(.52, .13), (.45, .56), (.370, 1.14), (.345, 1.48), (.365, 1.88), (.405, 2.21), (.370, 2.24), (.330, 1.94)], sides=20, smooth=40, **k); m.lathe('dark', [(.335, 1.99), (0, 1.99)], sides=20, **k); hoop(m, 'glow', [(.23, 1.985), (.315, 1.985), (.315, 2.015), (.23, 2.015)], sides=20, **k)
    m.lathe('team', [(.390, 1.08), (.366, 1.40), (.368, 1.60)], sides=20, smooth=40, **k); hoop(m, 'dark', [(.360, 1.02), (.404, 1.02), (.400, 1.09), (.360, 1.09)], sides=20, **k); hoop(m, 'dark', [(.350, 1.59), (.384, 1.59), (.388, 1.65), (.350, 1.65)], sides=20, **k); hoop(m, 'plate', [(.360, 2.10), (.422, 2.10), (.436, 2.22), (.418, 2.27), (.360, 2.27)], sides=20, smooth=25, **k)
    first = m.count(); f = facing(0); q = V(t); m.loft('plate', [[tuple(q + V(f(u, o + d, z))) for u, d in ((-.040, -.05), (-.040, .07), (.040, .07), (.040, -.05))] for o, z in ((.52, .13), (.465, .52), (.415, .90))], mirror=True, sym=False, bevel=.012); m.repeat(first, turns=(45, 90, 135, 180, 225, 270, 315), about=t)
    # cables with orange collars
    for path in ([(.90, .02, .44), (1.12, .00, .56), (1.17, -.26, .60), (1.12, -.52, .46)], [(.78, -.18, .46), (.92, -.30, .64), (.90, -.48, .66), (.84, -.64, .52)], [(.92, .52, .40), (1.10, .60, .56), (1.22, .74, .58), (1.24, .88, .50)]):
        m.tube('rubber', path, .052, sides=8, mirror=True, smooth=60)
        for a, b in ((path[0], path[1]), (path[-1], path[-2])): d = V(b) - V(a); m.tube('orange', [V(a), V(a) + d.normalized() * .07], .070, sides=8, mirror=True)
    # transformers in front, pumps beside them
    m.box('paint', (.46, .50, .34), (1.22, 1.06, .30), mirror=True, bevel=.024); m.box('dark', (.38, .42, .03), (1.22, 1.06, .475), mirror=True, bevel=.006); first = m.count(); m.lathe('white', [(.05, 0), (.05, .03), (.075, .04), (.05, .055), (.07, .075), (.045, .09), (.062, .11), (.04, .13), (.03, .16)], (1.12, 1.17, .48), sides=9, mirror=True); m.cyl('glow', .032, .03, (1.12, 1.17, .635), sides=8, mirror=True); m.repeat(first, (.20, 0, 0)); m.slats('metal', (.34, .16, .03), (1.22, .93, .50), 4, frame='dark', mirror=True)
    m.box('orange', (.30, .012, .05), (1.22, 1.315, .36), mirror=True); m.box('dark', (.24, .34, .20), (1.36, .30, .24), mirror=True, bevel=.02)
    p = m.part('pump', 'pump', (1.36, .30, .4), axis=(0, 0, 1), value=.13); first = m.count(); m.cyl('metal', .062, .22, (1.36, .38, .22), sides=10, part=p, mirror=True); m.cyl('orange', .075, .05, (1.36, .38, .43), sides=10, part=p, mirror=True, bevel=.01); m.repeat(first, (0, -.17, 0))
    # way in
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.30, 1.12, .13), (.30, 1.44, .13), (.30, 1.12, .62), (.30, 1.36, .58), (.22, 1.12, .70), (.22, 1.30, .68))], bevel=.022); m.box('dark', (.40, .04, .42), (0, 1.415, .35), rot=(6, 0, 0), bevel=.01); m.box('metal', (.32, .04, .36), (0, 1.43, .33), rot=(6, 0, 0), bevel=.008); m.box('glow', (.26, .03, .035), (0, 1.40, .585), rot=(6, 0, 0)); m.box('team', (.34, .14, .03), (0, 1.21, .700), rot=(-6, 0, 0), bevel=.006)
    for s in (1, -1): m.mark('chimney', (s * 1.00, -.96, 2.28), aim=(0, 0, 1))
    m.mark('smoke', (0, .3, 1.5)); m.mark('smoke', (.9, -.7, 1.0)); m.mark('smoke', (-1.0, .9, .6)); m.mark('lamp', (0, 1.5, .6)); return done(m)


def al_radar():
    m = Model('al_radar', PALETTE, 23); base(m, 1.7, 1.7, .42)
    # bunker
    m.plate('dark', ring(1.30), .13, .92, .16)
    for a, mat in ((90, 'paint'), (45, 'plate'), (0, 'paint'), (-45, 'plate'), (-90, 'paint')):
        k = dict(mirror=abs(a) < 90); clad(m, mat, a, (1.215, .13), (1.05, .92), .445, .09, .09, half2=.37, bevel=.022, **k)
        if a in (45, -45): clad(m, 'team', a, (1.265, .30), (1.165, .76), .27, .025, .06, half2=.24, bevel=.008, **k)
        else: m.box('dark', (.05, .54, .16), facing(a)(0, 1.205, .66), rot=(0, -12, a), bevel=.012, **k); m.box('glow', (.05, .42, .045), facing(a)(0, 1.220, .665), rot=(0, -12, a), **k)
    m.bolts('metal', [facing(a)(u, 1.29, .24) for a in (45, -45) for u in (-.34, .34)], .024, up=(.7, 0, .3), mirror=True)
    m.plate('plate', ring(1.17), .90, 1.02, .05, bevel=.022); m.plate('deep', ring(1.03), 1.01, 1.035)
    m.hull('paint', [facing(0)(u, o, z) for u, o in ((-.33, .94), (.33, .94), (-.23, .66), (.23, .66)) for z in (1.03, 1.075)], mirror=True, bevel=.010)
    for a in (90, 45, -45, -90): m.hull('team', [facing(a)(u, o, z) for u, o in ((-.33, .94), (.33, .94), (-.23, .66), (.23, .66)) for z in (1.03, 1.075)], mirror=abs(a) < 90, bevel=.010)
    m.slats('metal', (.18, .34, .035), (.80, 0, 1.085), 5, frame='dark', mirror=True)
    # way in, stores
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.34, 1.05, .13), (.34, 1.50, .13), (.34, 1.00, .68), (.34, 1.40, .64), (.25, .98, .78), (.25, 1.32, .76))], bevel=.024); m.box('dark', (.46, .04, .48), (0, 1.468, .38), rot=(7, 0, 0), bevel=.01); m.box('metal', (.38, .04, .42), (0, 1.482, .36), rot=(7, 0, 0), bevel=.008); m.box('glow', (.30, .03, .04), (0, 1.450, .645), rot=(7, 0, 0)); m.box('orange', (.34, .03, .035), (0, 1.500, .20), rot=(7, 0, 0))
    m.box('paint', (.26, .50, .36), (1.46, .30, .32), mirror=True, bevel=.022); m.slats('metal', (.17, .40, .03), (1.46, .30, .505), 6, frame='dark', mirror=True); m.tube('rubber', [(1.44, .02, .28), (1.46, -.25, .24), (1.36, -.45, .28)], .045, sides=7, mirror=True, smooth=60)
    crate(m, (.95, 1.36, .14), (.26, .22, .20), 'plate', 45); crate(m, (-.98, 1.34, .14), (.24, .22, .18), 'paint', -30); crate(m, (-1.24, 1.10, .14), (.24, .20, .24), 'plate', -50)
    # masts in the back corners, outside the circle of the turning dish
    for x, h in ((1.16, 2.35), (-1.16, 1.75)):
        y = -1.20; m.plate('paint', ring(.17, 6), .13, .30, .04, at=(x, y, 0), sym=False, bevel=.014); m.cyl('metal', .045, h * .55, (x, y, .28), r2=.032, sides=7, sym=False); m.cyl('orange', .050, .06, (x, y, .20 + h * .55), sides=8, sym=False); m.cyl('metal', .026, h * .45, (x, y, .20 + h * .55), r2=.016, sides=6, sym=False)
        for k, (w, q) in enumerate(((.34, .62), (.28, .76), (.20, .90))): m.box('white', (w, .035, .05) if k % 2 else (.035, w, .05), (x, y, .14 + h * q), sym=False, bevel=.006)
        m.box('glow', (.055, .055, .055), (x, y, .20 + h), sym=False)
    # turntable and fork
    m.cyl('dark', .60, .07, (0, 0, 1.03), sides=22, bevel=.014); s = m.part('dish', 'spin', (0, 0, 1.1), value=.035); m.cyl('gun', .50, .08, (0, 0, 1.09), sides=20, part=s, bevel=.014); m.hull('paint', [(q * x, y, z) for q in (-1, 1) for x, y, z in ((.30, .26, 1.16), (.34, -.34, 1.16), (.22, .12, 1.55), (.24, -.34, 1.72))], part=s, bevel=.024)
    m.hull('plate', [(x, y, z) for x, y, z in ((.27, .28, 1.16), (.42, .24, 1.16), (.27, -.38, 1.16), (.42, -.34, 1.16), (.24, -.10, 2.02), (.34, -.12, 1.98), (.24, -.38, 1.96), (.34, -.36, 1.92))], part=s, mirror=True, bevel=.022); m.cyl('orange', .10, .10, (.30, -.23, 1.88), axis='x', sides=12, part=s, mirror=True, bevel=.012)
    m.box('team', (.30, .03, .34), (0, -.385, 1.45), rot=(4, 0, 0), part=s, bevel=.006); m.box('dark', (.40, .16, .14), (0, -.40, 1.24), part=s, bevel=.014)
    # the dish: twelve petals on a dark bowl
    at, tilt = V((0, -.02, 2.06)), (-50, 0, 0); k = dict(part=s, at=at, rot=tilt); bowl = lambda r: (r, r * r * .27); turn = Euler((math.radians(-50), 0, 0)).to_matrix(); place = lambda x, y, z: at + turn @ V((x, y, z))
    m.lathe('dark', [(.0, -.10), (.30, -.10), (.70, .03), (1.16, .30), (1.18, .345), (.80, .14), (.40, .015), (0, -.02)], sides=24, smooth=40, **k)
    for j, (mat, r0, r1) in enumerate((('white', .27, .84), ('white', .87, 1.10))):
        for q in (0, 1):
            first = m.count(); c = 30 * q + 15; shell(m, 'team' if j and q else mat, [bowl(r0), bowl((r0 + r1) / 2), bowl(r1)], c - 13.8, c + 13.8, .030, 3, smooth=40, sym=False, **k); around(m, first, (60, 120, 180, 240, 300), turn @ V((0, 0, 1)), at)
    hoop(m, 'plate', [(1.115, .335), (1.20, .375), (1.235, .42), (1.215, .455), (1.13, .395)], sides=24, smooth=30, **k)
    first = m.count(); m.loft('dark', [[place(x, w, z) for w in (-.03, .03) for x, z in (((r, r * r * .27 - .05), (r, r * r * .27 - d)) if w < 0 else ((r, r * r * .27 - d), (r, r * r * .27 - .05)))] for r, d in ((.20, .24), (.60, .22), (1.08, .10))], part=s, sym=False, bevel=.008); around(m, first, (45, 90, 135, 180, 225, 270, 315), turn @ V((0, 0, 1)), at)
    m.lathe('gun', [(.0, -.26), (.24, -.26), (.30, -.18), (.30, -.04)], sides=14, smooth=25, **k); m.lathe('dark', [(.24, .02), (.22, .07), (.10, .09), (0, .09)], sides=14, smooth=25, **k); hoop(m, 'glow', [(.13, .085), (.185, .075), (.185, .092), (.13, .10)], sides=14, **k)
    for a in (90, 210, 330): c, d = math.cos(math.radians(a)), math.sin(math.radians(a)); m.tube('metal', [place(c * .74, d * .74, .15), place(c * .05, d * .05, .96)], .024, sides=6, part=s, sym=False)
    m.lathe('paint', [(0, 1.12), (.07, 1.10), (.11, 1.02), (.11, .92), (.07, .86)], sides=10, smooth=25, **k); m.lathe('orange', [(.075, .865), (.05, .80)], sides=10, **k); m.lathe('glow', [(.05, .805), (.03, .76), (0, .76)], sides=8, **k)
    m.mark('smoke', (.6, .6, 1.1)); m.mark('smoke', (-.7, -.4, 1.1)); m.mark('lamp', (0, 1.6, .7)); return done(m)


def al_refinery():
    m = Model('al_refinery', PALETTE, 22); bx = -.69; base(m, 2.3, 2.3, .46, way=(bx - 1.11, bx + 1.11, .19))
    # unloading bay on the left: dark floor, guide lines, low walls
    for s in (1, -1):
        m.box('orange', (.055, 1.62, .012), (bx + s * .82, 1.28, .030), sym=False)
    for i in range(3): chevron(m, 'mark', (bx, .98 + i * .42, .024), .30, .065, 180, sym=False)
    m.box('paint', (.17, 1.70, .30), (-1.93, 1.12, .29), bevel=.024); m.box('plate', (.19, .22, .36), (-1.93, 1.96, .32), bevel=.022); m.box('plate', (.19, .22, .36), (-1.93, .30, .32), bevel=.022)
    for y in (.72, 1.12, 1.52): strip(m, (-1.93, y, .445), (.05, .26, .03))
    m.box('paint', (.17, 1.30, .22), (.54, 1.32, .25), bevel=.024); m.box('plate', (.19, .22, .28), (.54, 1.96, .28), bevel=.022)
    for y in (1.02, 1.42): strip(m, (.54, y, .365), (.05, .26, .03))
    for x in (-1.93, .54): m.cyl('dark', .035, .62, (x, 1.96, .46), sides=7); m.box('dark', (.16, .16, .07), (x, 1.96, 1.10), bevel=.012, sym=False); m.box('glow', (.11, .11, .03), (x, 1.96, 1.065), sym=False); m.mark('lamp', (x, 1.96, 1.0))
    # ore pit at the back of the bay
    for x, y, w, d, h in ((bx, .12, 1.92, .12, .31), (bx - .90, -.26, .12, .64, .28), (bx + .90, -.26, .12, .64, .28)): m.box('plate', (w, d, h), (x, y, .13 + h / 2), bevel=.022, sym=False)
    m.box('orange', (1.30, .014, .06), (bx, .183, .36), sym=False); m.plate('ore', rect(1.68, .66, .04, at=(bx, -.24)), .14, .27)
    for i in range(12): x = bx + (i % 6 - 2.5) * .29 + m.random.uniform(-.05, .05); lump(m, 'ore', (x, -.10 - .24 * (i // 6), .28 + m.random.uniform(-.02, .04)), m.random.uniform(.11, .17))
    for i in range(5): m.box('dark', (.045, .72, .045), (bx - .60 + i * .30, -.22, .43), sym=False)
    # screw conveyor from the pit up into the hall
    a, b = V((bx, -.18, .40)), V((bx, -1.34, 1.80)); d = (b - a).normalized(); up = V((0, -d.z, d.y)) * -1; up = up if up.z > 0 else -up; long = (b - a).length
    for s in (1, -1): bar(m, 'plate', a + V((s * .33, 0, 0)), b + V((s * .33, 0, 0)), .075, .24, up, bevel=.016, sym=False); bar(m, 'orange', a + V((s * .33, 0, 0)) + up * .125, b + V((s * .33, 0, 0)) + up * .125, .03, .012, up, sym=False)
    panel(m, 'dark', a - up * .16, (1, 0, 0), d, [(-.31, 0), (.31, 0), (.31, long), (-.31, long)], .05, sym=False)
    for i in range(9): q = a + d * (.12 + i * .19) - up * .10; lump(m, 'ore', q + V((m.random.uniform(-.12, .12), 0, 0)), m.random.uniform(.12, .15), .7)
    w = m.part('screw', 'spin', a, axis=tuple(d), value=.45); m.tube('metal', [a - d * .05, b], .055, sides=8, part=w, sym=False); side = V((1, 0, 0)); n = 44; pitch = .34; verts = []
    for i in range(n + 1):
        t = i / n; ang = 2 * math.pi * t * long / pitch; e = side * math.cos(ang) + up * math.sin(ang); c = a + d * (t * (long - .06)); verts += [c + e * .05 - d * .012, c + e * .225 - d * .012, c + e * .225 + d * .012, c + e * .05 + d * .012]
    m.mesh('metal', verts, [[4 * i + p, 4 * i + 4 + p, 4 * i + 4 + (p + 1) % 4, 4 * i + (p + 1) % 4] for i in range(n) for p in range(3)], part=w, sym=False, smooth=50)
    for y, z in ((-.62, .62), (-1.0, 1.05)):
        for s in (1, -1): m.box('dark', (.07, .07, z), (bx + s * .33, y, .13 + z / 2), sym=False)
    # hall at the back: white ribs, leaning plates
    core = [(-2.02, .13), (-2.02, 1.02), (-1.72, 1.40), (-1.10, 1.40), (-.86, 1.10), (-.86, .13)]; frame = [(-2.14, .13), (-2.13, 1.06), (-1.76, 1.52), (-1.06, 1.52), (-.74, 1.14), (-.70, .13)]; ribs = (-2.02, -1.26, -.38, .30, .98)
    m.prism('dark', core, 1.50, x=-.52, sym=False)
    for x in ribs: m.prism('plate', frame, .055, x=x, bevel=.020, sym=False)
    for i, (l, r) in enumerate(zip(ribs, ribs[1:])):
        c, h = (l + r) / 2, (r - l) / 2 - .075; k = dict(bevel=.014, sym=False)
        if i != 1:
            clad(m, 'paint', 90, (-.86, .15), (-.86, .80), h, .07, .05, shift=-c, **k); clad(m, 'team' if i != 2 else 'paint', 90, (-.855, 1.115), (-1.095, 1.392), h, .07, .04, shift=-c, **k)
            m.box('dark', (h * 1.5, .04, .15), (c, -.79, .92), sym=False, bevel=.01); m.box('glow', (h * 1.3, .03, .05), (c, -.775, .92), sym=False)
        clad(m, 'paint', -90, (2.02, .15), (2.02, 1.0), h, .07, .05, shift=c, **k); clad(m, 'paint', -90, (2.01, 1.03), (1.73, 1.385), h, .07, .05, shift=c, **k); m.plate('paint', rect(2 * h, .56, .06, at=(c, -1.41)), 1.39, 1.45, .01, bevel=.012, sym=False)
    fan(m, (-1.64, -1.41, 1.45), .19, rim='plate'); m.slats('metal', (.36, .38, .04), (-.04, -1.41, 1.47), 6, frame='dark', sym=False); fan(m, (.64, -1.41, 1.45), .19, rim='plate')
    panel(m, 'paint', (1.035, 0, 0), (0, 1, 0), (0, 0, 1), [(-2.02, .20), (-2.02, 1.02), (-1.73, 1.38), (-1.10, 1.38), (-.85, 1.10), (-.82, .20)], .035, .012, bevel=.008, sym=False); panel(m, 'paint', (-2.075, 0, 0), (0, -1, 0), (0, 0, 1), [(2.02, .20), (2.02, 1.02), (1.73, 1.38), (1.10, 1.38), (.85, 1.10), (.82, .20)], .035, .012, bevel=.008, sym=False)
    # head house of the conveyor
    m.hull('plate', [(bx + s * x, y, z) for s in (-1, 1) for x, y, z in ((.44, -1.26, 1.44), (.44, -1.80, 1.44), (.44, -1.18, 1.98), (.44, -1.74, 1.98), (.36, -1.26, 2.12), (.36, -1.66, 2.12))], bevel=.026, sym=False); m.box('dark', (.62, .05, .42), (bx, -1.205, 1.74), rot=(-8, 0, 0), sym=False, bevel=.01); m.box('team', (.52, .30, .03), (bx, -1.46, 2.125), sym=False, bevel=.008); m.box('glow', (.44, .03, .035), (bx, -1.165, 2.00), sym=False)
    # two silos with a walk between them, a gas tank behind
    first = m.count(); s = (1.45, .98, 0); k = dict(at=s, sym=False); m.lathe('dark', [(.66, .13), (.66, .24), (.60, .30)], sides=20, smooth=20, **k); m.lathe('white', [(.585, .28), (.585, 1.96)], sides=20, smooth=40, **k); m.lathe('sheet', [(.603, .92), (.603, 1.48)], sides=20, smooth=40, **k)
    for z in (.50, .90, 1.50, 1.94): hoop(m, 'dark', [(.58, z - .03), (.622, z - .03), (.622, z + .03), (.58, z + .03)], sides=20, **k)
    m.lathe('team', [(.625, 1.96), (.60, 2.02), (.24, 2.26), (.20, 2.26)], sides=20, smooth=20, **k); m.lathe('dark', [(.20, 2.25), (.20, 2.34), (.16, 2.38), (0, 2.38)], sides=12, smooth=20, **k)
    for q in range(6): f = facing(60 * q + 30); m.box('plate', (.47, .055, .035), V(s) + V(f(0, .425, 2.147)), rot=(0, 33.7, 60 * q + 30), sym=False, bevel=.008)
    m.repeat(first, (0, -1.34, 0)); m.box('dark', (.30, .86, .05), (1.02, .31, 2.03), sym=False, bevel=.01); m.box('orange', (.03, .86, .035), (.87, .31, 2.17), sym=False); m.box('orange', (.03, .86, .035), (1.17, .31, 2.17), sym=False)
    for y in (-.08, .31, .70):
        for x in (.87, 1.17): m.box('dark', (.03, .03, .14), (x, y, 2.10), sym=False)
    for z in np.arange(.40, 2.0, .16): m.box('metal', (.16, .03, .03), (.98, 1.40, z), rot=(0, 0, -42), sym=False)
    for dx, dy in ((-.06, .054), (.06, -.054)): m.box('dark', (.03, .03, 1.75), (.98 + dx, 1.40 + dy * -1, 1.12), rot=(0, 0, -42), sym=False)
    k = dict(at=(1.62, -1.52, 0), sym=False); m.lathe('sheet', [(.40, .13), (.42, .30), (.42, .72), (.34, .90), (.18, 1.00), (0, 1.03)], sides=18, smooth=50, **k); hoop(m, 'orange', [(.41, .50), (.435, .50), (.435, .56), (.41, .56)], sides=18, **k); m.cyl('dark', .09, .08, (1.62, -1.52, 1.0), sides=10, bevel=.012)
    # pipes and chimney
    m.tube('metal', [(1.04, -1.20, 1.10), (1.24, -1.20, 1.10), (1.30, -1.14, 1.16), (1.30, -.80, 1.55), (1.30, -.70, 2.10)], .062, sides=8, smooth=50); m.tube('metal', [(1.62, -1.52, 1.06), (1.62, -1.20, 1.20), (1.62, -.92, 1.02), (1.62, -.88, .60)], .050, sides=8, smooth=50); m.tube('dark', [(.82, .98, .30), (.66, .98, .30), (.60, .92, .30), (.60, -.60, .30)], .065, sides=8, smooth=50)
    for y in (.60, .10, -.40): m.box('plate', (.20, .07, .20), (.60, y, .24), sym=False, bevel=.012)
    k = dict(at=(-1.64, -1.86, 0), sym=False); m.lathe('sheet', [(.24, 1.0), (.22, 1.55), (.17, 2.55), (.20, 2.60), (.20, 2.70), (.15, 2.70), (.15, 2.50)], sides=14, smooth=30, **k); hoop(m, 'orange', [(.17, 2.28), (.205, 2.28), (.20, 2.36), (.17, 2.36)], sides=14, **k); hoop(m, 'white', [(.18, 1.90), (.215, 1.90), (.205, 2.10), (.18, 2.10)], sides=14, **k); m.lathe('dark', [(.152, 2.55), (0, 2.55)], sides=14, **k)
    m.mark('chimney', (-1.64, -1.86, 2.72), aim=(0, 0, 1)); m.mark('dock', (bx, 1.30, .03)); m.mark('smoke', (-.1, -1.4, 1.5)); m.mark('smoke', (1.45, .3, 2.1)); m.mark('smoke', (-1.6, -1.2, 1.5)); return done(m)


def al_factory():
    m = Model('al_factory', PALETTE, 24); base(m, 2.6, 2.6, .50, way=(-1.42, 1.42, .10), even=False)
    # the hall: white frames across, leaning shoulders and roof plates between them; the front bay is hollow behind the gate
    cut = lambda d, foot=.13: [(2.20 + d, foot), (2.20 + d, 1.40 + d * .4), (1.72 + d * .4, 1.98 + d), (-1.72 - d * .4, 1.98 + d), (-2.20 - d, 1.40 + d * .4), (-2.20 - d, foot)]
    panel(m, 'dark', (0, .16, 0), (1, 0, 0), (0, 0, 1), cut(0), 2.42); m.box('dark', (.72, 1.30, 1.36), (1.80, .76, .80), mirror=True); m.hull('dark', [(s * x, y, z) for s in (-1, 1) for y in (.12, 1.40) for x, z in ((2.16, 1.42), (1.72, 1.97), (2.16, 1.36), (1.3, 1.86))])
    for y in (.52, -.42, -1.36, -2.24): panel(m, 'plate', (0, y + .06, 0), (1, 0, 0), (0, 0, 1), cut(.13), .12, bevel=.024)
    bays = ((.96, .36), (.05, .375), (-.89, .375), (-1.80, .345))
    for i, (y, h) in enumerate(bays):
        k = dict(shift=y, mirror=True, bevel=.018); clad(m, 'paint', 0, (2.195, .15), (2.195, 1.32), h, .07, .06, **k); clad(m, 'team' if i in (1,) else 'paint', 0, (2.19, 1.425), (1.735, 1.965), h, .08, .06, **k)
        if i: m.box('dark', (.05, h * 1.3, .16), (2.265, y, 1.10), mirror=True, bevel=.012); m.box('glow', (.04, h * 1.1, .045), (2.285, y, 1.10), mirror=True)
        if i in (1, 3):
            for j in range(4): m.box('dark', (.05, .07, .40), (2.265, y - .21 + j * .14, .52), mirror=True)
    # roof: team colour over the gate, two glazed bays, two big fans at the back
    m.plate('team', rect(3.10, .60, .10, at=(0, .96)), 1.97, 2.05, .015, bevel=.016); first = m.count()
    m.plate('paint', rect(3.28, .73, .08, at=(0, .05)), 1.97, 2.03, .012, bevel=.014); m.repeat(first, (0, -.94, 0))
    for y in (.05, -.89):
        first = m.count() if y > 0 else first
        if y > 0:
            m.plate('plate', rect(1.06, .54, .10, at=(.70, y)), 2.02, 2.07, .012, mirror=True, bevel=.012); m.hull('glass', [(.70 + s * x, y + q, z) for s in (-1, 1) for x, q, z in ((.46, .20, 2.06), (.46, -.20, 2.06), (.40, 0, 2.17))], mirror=True); m.box('glow', (.80, .035, .03), (.70, y, 2.165), mirror=True)
            for x in (.48, .92): m.hull('plate', [(x + s * .025, y + q, z) for s in (-1, 1) for q, z in ((.22, 2.06), (-.22, 2.06), (0, 2.19))], mirror=True)
            last = m.count(); m.repeat(first, (0, -.94, 0), last=last)
    m.plate('paint', rect(3.28, .67, .08, at=(0, -1.80)), 1.97, 2.03, .012, bevel=.014); fan(m, (.72, -1.80, 2.03), .25, mirror=True, rim='plate', high=.09, speed=.9, blades=6); m.slats('metal', (.42, .44, .05), (0, -1.80, 2.05), 7, frame='dark')
    # crane on rails
    m.box('dark', (.10, 3.42, .09), (1.50, -.55, 2.07), mirror=True, bevel=.014); m.box('metal', (.045, 3.40, .03), (1.50, -.55, 2.125), mirror=True)
    c = m.part('crane', 'pump', (0, -1.75, 2.2), axis=(0, 1, 0), value=1.35); m.box('orange', (.17, .44, .15), (1.50, -1.75, 2.215), part=c, mirror=True, bevel=.022); m.box('dark', (.10, .14, .10), (1.50, -1.75, 2.32), part=c, mirror=True, bevel=.012)
    for y in (-.10, .10): m.hull('plate', [(s * x, -1.75 + y + d, z) for s in (-1, 1) for d in (-.035, .035) for x, z in ((1.56, 2.30), (1.56, 2.40), (.90, 2.27), (.90, 2.46))], part=c, bevel=.012)
    t = m.part('trolley', 'pump', (.55, -1.75, 2.4), c, (-1, 0, 0), 1.0); m.box('paint', (.34, .36, .13), (.55, -1.75, 2.50), part=t, sym=False, bevel=.022); m.box('team', (.24, .22, .02), (.55, -1.75, 2.572), part=t, sym=False, bevel=.005); m.box('dark', (.12, .10, .22), (.55, -1.75, 2.36), part=t, sym=False, bevel=.012); m.cyl('metal', .05, .20, (.45, -1.75, 2.30), axis='x', sides=10, part=t, sym=False)
    # front: two armoured gate posts, beam with lights
    m.hull('plate', [(x, y, z) for x, y, z in ((1.34, 1.38, .13), (2.32, 1.38, .13), (1.34, 1.70, .13), (2.24, 1.70, .13), (1.34, 1.64, 1.72), (2.24, 1.64, 1.36), (1.34, 1.38, 1.98), (2.32, 1.38, 1.44), (1.84, 1.38, 2.02), (1.80, 1.60, 1.84), (1.34, 1.60, 1.90))], mirror=True, bevel=.030)
    panel(m, 'team', (1.80, 1.688, .46), (-1, 0, 0), (0, -.045, 1), rect(.56, .86, .10, (1, .4, .4, .4), (0, .43)), .03, .008, mirror=True, bevel=.006)
    for i in range(5): m.box('orange', (.10, .014, .055), (1.395, 1.692 - i * .008, .30 + i * .26), rot=(0, 38, 0), mirror=True)
    m.box('dark', (2.72, .30, .20), (0, 1.50, 1.90), bevel=.026); m.box('paint', (2.90, .40, .09), (0, 1.48, 2.02), bevel=.022); m.box('glow', (1.90, .03, .05), (0, 1.655, 1.90)); m.box('orange', (.22, .30, .10), (1.16, 1.52, 1.865), mirror=True, bevel=.012)
    # inside: floor marks, lamps under the roof
    m.box('dark', (2.86, .05, 1.80), (0, .13, .92)); m.box('dark', (.06, 1.28, 1.80), (1.45, .76, .92), mirror=True); m.box('glow', (.05, .90, .06), (1.41, .76, 1.30), mirror=True); m.box('glow', (1.6, .05, .06), (0, .17, 1.20))
    # gate: four leaves that slide behind the posts
    for name, x, y, way in (('gate', .335, 1.40, 1.30), ('gate2', .985, 1.335, .66)):
        d = m.part(name, 'door', (x, y, .9), axis=(1, 0, 0), value=way); m.box('deep', (.66, .05, 1.80), (x, y, .925), part=d, mirror=True, bevel=.014)
        for z in (.42, .84, 1.26): m.box('paint', (.56, .03, .34), (x, y + .03, z), part=d, mirror=True, bevel=.010)
        m.box('orange', (.60, .03, .09), (x, y + .03, .13), part=d, mirror=True, bevel=.006)
    # drive with kerbs and arrows
    m.box('orange', (.06, 1.20, .010), (1.24, 1.96, .028), mirror=True)
    for i in range(3): chevron(m, 'mark', (0, 1.98 + i * .22, .024), .42, .085, 0)
    m.box('plate', (.13, .84, .12), (1.52, 2.12, .19), mirror=True, bevel=.022)
    for y in (1.90, 2.34): strip(m, (1.52, y, .255), (.045, .24, .03), mirror=True)
    # back wall: plates, cooler, two exhaust towers
    k = dict(bevel=.018); clad(m, 'paint', -90, (2.36, .20), (2.36, 1.22), .52, .06, .08, **k); clad(m, 'paint', -90, (2.36, .20), (2.36, 1.22), .52, .06, .08, shift=1.24, corners=(1, 1, .6, .6), mirror=True, **k); clad(m, 'deep', -90, (2.36, 1.32), (2.36, 1.86), 1.50, .05, .22, corners=(1, 1, .3, .3), **k)
    for x in (.34, 1.02): m.box('dark', (.46, .04, .20), (x, -2.415, 1.60), mirror=True, bevel=.012); m.box('glow', (.36, .03, .045), (x, -2.43, 1.60), mirror=True)
    for i in range(5): m.box('dark', (.74, .05, .06), (0, -2.43, .40 + i * .15), bevel=.008)
    m.hull('plate', [(x, y, z) for x, y, z in ((1.62, -2.30, .13), (2.22, -2.30, .13), (1.62, -2.52, .13), (2.12, -2.52, .13), (1.66, -2.02, 1.90), (2.06, -2.02, 1.90), (1.66, -2.44, 2.30), (2.02, -2.44, 2.30), (1.66, -2.06, 2.36), (2.02, -2.06, 2.36))], mirror=True, bevel=.026); m.box('dark', (.26, .28, .04), (1.84, -2.24, 2.355), rot=(-9, 0, 0), mirror=True); m.slats('metal', (.24, .26, .04), (1.84, -2.24, 2.375), 4, mirror=True)
    # foreman's cabin over the right gate post
    k = dict(sym=False); m.hull('paint', [(x, y, z) for x, y, z in ((1.42, .82, 1.96), (2.02, .82, 1.90), (1.42, 1.56, 1.96), (2.02, 1.56, 1.80), (1.38, .78, 2.18), (2.06, .78, 2.18), (1.38, 1.62, 2.18), (2.06, 1.62, 2.18))], bevel=.022, **k); m.hull('dark', [(x, y, z) for x, y, z in ((1.42, .82, 2.17), (2.02, .82, 2.17), (1.42, 1.58, 2.17), (2.02, 1.58, 2.17), (1.50, .90, 2.50), (1.94, .90, 2.50), (1.50, 1.44, 2.50), (1.94, 1.44, 2.50))], **k)
    panel(m, 'glass', (1.72, 1.585, 2.20), (-1, 0, 0), (0, -.14, .33), [(-.25, 0), (.25, 0), (.19, .32), (-.19, .32)], .016, **k); panel(m, 'glass', (2.025, 1.20, 2.20), (0, 1, 0), (-.08, 0, .33), [(-.32, 0), (.32, 0), (.22, .32), (-.25, .32)], .016, **k); panel(m, 'glass', (1.415, 1.20, 2.20), (0, -1, 0), (.08, 0, .33), [(-.32, 0), (.32, 0), (.25, .32), (-.22, .32)], .016, **k)
    m.plate('plate', rect(.60, .70, .09, at=(1.72, 1.17)), 2.49, 2.56, .012, bevel=.014, **k); m.plate('team', rect(.44, .52, .07, at=(1.72, 1.17)), 2.555, 2.58, bevel=.008, **k); m.box('glow', (.42, .03, .03), (1.72, 1.60, 2.195), **k)
    # yard: fuel tanks on the left, stores on the right, cooling units along the sides
    for x in (-2.18, -1.84): m.lathe('white', [(0, .0), (.13, .02), (.155, .08), (.155, .52), (.13, .58), (0, .60)], (x, 1.82, .34), axis='y', sides=12, sym=False, smooth=40); m.cyl('orange', .160, .05, (x, 2.10, .34), axis='y', sides=12, sym=False); m.box('dark', (.26, .46, .10), (x, 2.12, .17), sym=False)
    m.tube('metal', [(-2.18, 1.86, .48), (-2.18, 1.78, .56), (-1.84, 1.78, .56), (-1.84, 1.86, .48)], .028, sides=6, sym=False)
    crate(m, (2.02, 2.16, .14), (.42, .30, .26), 'plate', 0); crate(m, (2.06, 1.86, .14), (.34, .22, .20), 'paint', 5); crate(m, (2.00, 2.17, .40), (.28, .22, .16), 'orange', -10)
    m.box('deep', (.20, .56, .42), (2.38, -.89, .35), mirror=True, bevel=.024); m.slats('metal', (.14, .46, .03), (2.38, -.89, .57), 7, frame='dark', mirror=True); m.tube('metal', [(2.38, .30, .20), (2.38, -.55, .20)], .05, sides=8, mirror=True); m.box('plate', (.18, .10, .16), (2.38, .10, .20), mirror=True, bevel=.012)
    antenna(m, (1.60, .98, 2.57), .28); m.mark('exit', (0, 3.6, 0)); m.mark('lamp', (.8, 1.9, 1.7)); m.mark('lamp', (-.8, 1.9, 1.7)); m.mark('smoke', (.7, -1.8, 2.2)); m.mark('smoke', (-.9, 0, 2.2)); m.mark('smoke', (0, 1.4, 2.1)); return done(m)


def al_lab():
    m = Model('al_lab', PALETTE, 25); base(m, 2.1, 2.1, .46); y0 = -.12; k0 = dict(at=(0, y0, 0))
    # three wings, higher towards the middle: dark core, white frames, leaning plates
    def wing(turn, **q):
        f0 = facing(turn); f = lambda u, o, z: tuple(V(f0(u, o, z)) + V((0, y0, 0))); end = 1.98 if turn == 0 else 1.90
        top = lambda o: 1.40 - (o - .7) * .38; w = lambda o: .72 - (o - .7) * .12
        def block(mat, o0, o1, g, dz, **p): m.hull(mat, [f(a * u, o, z) for o in (o0, o1) for a in (-1, 1) for u, z in ((w(o) + g, .13), (w(o) + g, top(o) - .38 + dz), (w(o) - .22 + g * .6, top(o) + dz))], **p, **q)
        block('dark', .60, end, -.05, -.05); block('plate', .92, 1.02, .05, .05, bevel=.020); block('plate', end - .10, end, .05, .05, bevel=.020)
        m.box('paint', (.06, .76, .50), f(0, end + .015, .42), rot=(0, 0, turn), bevel=.018, **q); m.box('dark', (.05, .56, .14), f(0, end + .04, .54), rot=(0, 0, turn), bevel=.01, **q); m.box('glow', (.05, .44, .045), f(0, end + .052, .54), rot=(0, 0, turn), **q)
        o0, o1 = 1.05, end - .13; a = lambda u, o, z: V(f(u, o, z)); r = V(f0(0, 1, 0)); s = V(f0(1, 0, 0))
        m.hull('team', [a(i * (w(o) - .25), o, top(o) - .04 + h) for i in (-1, 1) for o in (o0, o1) for h in (0, .06)], bevel=.012, **q)
        for i in (-1, 1):
            m.hull('paint', [a(i * x, o, z + h) for o in (o0, o1) for h in (0, .055) for x, z in ((w(o) - .205, top(o) - .045), (w(o) - .015, top(o) - .37))], bevel=.012, sym=False, **q)
            m.hull('paint', [a(i * x, o, z) for o in (o0, o1) for x in (w(o) - .05, w(o) + .015) for z in (.14, top(o) - .60)], bevel=.012, sym=False, **q); m.hull('glow', [a(i * x, o, z) for o in (o0 + .06, o1 - .06) for x in (w(o) - .06, w(o) - .02) for z in (top(o) - .52, top(o) - .47)], sym=False, **q)
    wing(0, mirror=True); wing(-90)
    # drum
    m.plate('dark', ring(1.0), .13, 1.0, .05, **k0)
    for a, mat in ((90, 'plate'), (45, 'paint'), (-45, 'paint')):
        k = dict(mirror=a != 90, **k0); clad(m, mat, a, (.935, .13), (.885, .96), .36, .08, .08, half2=.335, bevel=.020, **k)
        if a != 90: m.box('dark', (.05, .42, .30), V(facing(a)(0, .985, .56)) + V((0, y0, 0)), rot=(0, -4, a), mirror=True, bevel=.012); m.box('glass', (.05, .34, .22), V(facing(a)(0, 1.0, .56)) + V((0, y0, 0)), rot=(0, -4, a), mirror=True); m.box('glow', (.05, .34, .03), V(facing(a)(0, 1.005, .47)) + V((0, y0, 0)), rot=(0, -4, a), mirror=True)
    m.plate('plate', ring(1.03), .96, 1.09, .05, bevel=.022, **k0); m.plate('dark', ring(.86), 1.08, 1.11, **k0); hoop(m, 'glow', [(.28, 1.105), (.36, 1.105), (.36, 1.125), (.28, 1.125)], sides=20, **k0); m.lathe('gun', [(.26, 1.10), (.22, 1.20), (.12, 1.26), (0, 1.26)], sides=14, smooth=25, **k0)
    # open cage over the ring
    c = V((0, y0, 0)); arc = [(.90, 1.06), (.885, 1.34), (.79, 1.66), (.60, 1.94), (.36, 2.11)]; first = m.count(); f = facing(22.5); m.loft('white', [[tuple(c + V(f(u, o + d, z))) for u, d in ((-.042, -.045), (-.030, .05), (.030, .05), (.042, -.045))] for o, z in arc], mirror=True, bevel=.010, smooth=35); m.repeat(first, turns=(45, -45, -90), about=tuple(c))
    for a in (90, 45, 0, -45, -90): clad(m, 'glass', a, (.862, 1.09), (.845, 1.36), .305, .022, 0, half2=.295, mirror=abs(a) < 90, **k0); clad(m, 'metal', a, (.850, 1.36), (.846, 1.395), .305, .03, mirror=abs(a) < 90, **k0)
    hoop(m, 'plate', [(.30, 2.06), (.42, 2.05), (.40, 2.17), (.30, 2.19)], sides=16, smooth=25, **k0); m.lathe('dark', [(.31, 2.10), (.29, 2.20), (.12, 2.26), (.10, 2.34), (0, 2.34)], sides=14, smooth=25, **k0); m.cyl('metal', .030, .44, (0, y0, 2.32), sides=7, r2=.016); m.box('glow', (.07, .07, .07), (0, y0, 2.77)); hoop(m, 'orange', [(.05, 2.50), (.075, 2.50), (.075, 2.54), (.05, 2.54)], sides=10, **k0)
    # the ring turns, the core floats
    r = m.part('ring', 'spin', (0, y0, 1.45), value=.12); hoop(m, 'glow', [(.575, 1.425), (.635, 1.425), (.635, 1.475), (.575, 1.475)], sides=24, part=r, sym=False, smooth=60, **k0); first = m.count(); m.box('white', (.17, .16, .15), (.605, y0, 1.45), part=r, sym=False, bevel=.022); m.box('dark', (.19, .07, .10), (.605, y0, 1.45), part=r, sym=False); m.repeat(first, turns=(60, 120, 180, 240, 300), about=tuple(c))
    q = m.part('core', 'float', (0, y0, 1.52), value=.05); m.lathe('glow', [(0, 1.36), (.11, 1.41), (.155, 1.52), (.11, 1.63), (0, 1.68)], sides=10, part=q, sym=False, smooth=20, **k0); hoop(m, 'metal', [(.17, 1.50), (.205, 1.50), (.205, 1.54), (.17, 1.54)], sides=16, part=q, sym=False, **k0)
    # way in between two sample tanks
    m.hull('plate', [(s * x, y, z) for s in (-1, 1) for x, y, z in ((.36, .75, .13), (.36, 1.36, .13), (.36, .75, .72), (.36, 1.26, .68), (.27, .72, .83), (.27, 1.18, .80))], bevel=.024); m.box('dark', (.50, .04, .52), (0, 1.322, .40), rot=(8, 0, 0), bevel=.01); m.box('glass', (.40, .04, .44), (0, 1.336, .38), rot=(8, 0, 0)); m.box('glow', (.34, .03, .04), (0, 1.300, .685), rot=(8, 0, 0)); m.box('team', (.38, .30, .03), (0, .96, .825), rot=(-4, 0, 0), bevel=.008)
    m.hull('floor', [(s * .34, y, z) for s in (-1, 1) for y, z in ((1.36, .17), (1.36, .13), (1.86, .145), (1.86, .13))]); m.box('orange', (.05, .50, .02), (.37, 1.60, .155), mirror=True)
    first = m.count(); t = (1.12, 1.30, 0); k = dict(at=t, mirror=True); m.lathe('plate', [(.24, .13), (.24, .26), (.20, .30)], sides=12, smooth=20, **k); m.lathe('glow', [(.155, .29), (.155, .74)], sides=12, smooth=50, **k); m.lathe('plate', [(.20, .73), (.215, .77), (.215, .85), (.17, .90), (0, .90)], sides=12, smooth=20, **k)
    for a in (0, 90, 180, 270): m.box('dark', (.035, .06, .46), V(t) + V(facing(a + 45)(0, .172, .515)), rot=(0, 0, a + 45), mirror=True, sym=False)
    m.repeat(first, (.46, -.12, 0)); m.tube('rubber', [(1.12, 1.06, .24), (1.10, .86, .22), (.90, .62, .30)], .045, sides=7, mirror=True, smooth=60)
    crate(m, (1.02, -1.70, .14), (.30, .24, .22), 'plate', 20, mirror=True); m.lathe('sheet', [(.21, .13), (.22, .20), (.22, .62), (.16, .74), (0, .78)], (1.42, -1.42, 0), sides=14, mirror=True, smooth=45); hoop(m, 'orange', [(.215, .42), (.235, .42), (.235, .47), (.215, .47)], (1.42, -1.42, 0), sides=14, mirror=True)
    m.mark('smoke', (1.2, -.1, 1.2)); m.mark('smoke', (-1.2, -.1, 1.2)); m.mark('smoke', (0, -1.3, 1.2)); m.mark('lamp', (0, 1.6, .8)); m.mark('lamp', (1.3, 1.3, .7)); m.mark('lamp', (-1.3, 1.3, .7)); return done(m)


def al_airpad():
    m = Model('al_airpad', PALETTE, 26); base(m, 2.6, 2.6, .50, even=False); px, py = .68, .68; k = dict(at=(px, py, 0), sym=False)
    # landing pad: white rim in segments, dark ground, painted marks
    m.plate('dark', ring(1.88, 16), .13, .26, .03, **k); m.plate('floor', ring(1.62, 16), .25, .312, .01, bevel=.008, **k); at = V((px, py, 0)); top = .31
    first = m.count(); shell(m, 'plate', [(1.88, .135), (1.84, .29), (1.78, .325), (1.63, .33)], -10.2, 10.2, .06, 1, smooth=20, bevel=.012, **k); m.repeat(first, turns=[22.5 * i for i in range(1, 16)], about=(px, py, 0))
    first = m.count(); f = facing(11.25); m.box('dark', (.13, .15, .08), at + V(f(0, 1.77, .345)), rot=(0, 0, 11.25), sym=False, bevel=.014); m.box('glow', (.08, .10, .03), at + V(f(0, 1.77, .390)), rot=(0, 0, 11.25), sym=False); m.repeat(first, turns=[45 * i for i in range(1, 8)], about=(px, py, 0))
    hoop(m, 'mark', [(1.44, top), (1.51, top), (1.51, top + .010), (1.44, top + .010)], sides=48, **k); hoop(m, 'mark', [(.52, top), (.59, top), (.59, top + .010), (.52, top + .010)], sides=32, **k); hoop(m, 'glow', [(.36, top), (.40, top), (.40, top + .012), (.36, top + .012)], sides=32, **k); m.lathe('mark', [(.14, top), (.14, top + .010), (0, top + .010)], sides=16, **k)
    for a in (45, 135, 225, 315): shell(m, 'field', [(.70, top), (.70, top + .012)], a - 26, a + 26, -.63, 6, **k)
    for a in (0, 90, 180, 270):
        c, d = facing(a)(0, 1.05, 0)[:2]
        for q in (0, .20): c, d = facing(a)(0, 1.15 - q, 0)[:2]; chevron(m, 'orange', (px + c, py + d, top), .16, .05, a + 90, .010, sym=False)
    # control tower in the back corner
    t = V((-1.88, -1.84, 0)); q = dict(at=tuple(t), sym=False); m.plate('dark', ring(.44), .13, 1.72, .10, **q); m.plate('plate', ring(.58), .13, .34, .05, bevel=.022, **q)
    first = m.count(); f = facing(22.5); m.hull('plate', [tuple(t + V(f(u, o, z))) for u in (-.055, .055) for o, z in ((.40, .30), (.51, .30), (.31, 1.62), (.42, 1.62))], sym=False, bevel=.014); m.repeat(first, turns=[45 * i for i in range(1, 8)], about=tuple(t))
    for a in (0, 90, 180, 270): clad(m, 'paint', a, (.415, .40), (.345, 1.12), .125, .03, .03, half2=.105, bevel=.010, **q); clad(m, 'team', a, (.342, 1.18), (.315, 1.54), .100, .03, .03, bevel=.008, **q)
    for a in (45, 135, 315): clad(m, 'glow', a, (.385, .70), (.345, 1.30), .025, .02, **q)
    m.plate('paint', ring(.46), 1.60, 1.76, -.18, bevel=.018, **q); m.plate('plate', ring(.68), 1.75, 1.87, .02, bevel=.022, **q); m.plate('dark', ring(.60), 1.86, 2.26, .16, **q)
    for a in range(0, 360, 45): clad(m, 'glass', a, (.560, 1.885), (.418, 2.24), .205, .02, half2=.150, **q); clad(m, 'glow', a, (.566, 1.89), (.554, 1.92), .19, .02, **q)
    m.plate('plate', ring(.52), 2.24, 2.34, .05, bevel=.018, **q); m.plate('team', ring(.40), 2.335, 2.362, .015, bevel=.008, **q); m.cyl('dark', .06, .10, t + V((0, 0, 2.35)), sides=9, sym=False); scanner(m, tuple(t + V((0, 0, 2.53))), 0, .26, .17, .35, sym=False); m.box('glow', (.05, .05, .05), t + V((.24, -.22, 2.375)), sym=False)
    antenna(m, tuple(t + V((-.26, -.24, 2.33))), .40)
    # hangar along the back: ribs and leaning plates, gate towards the pad
    core = [(-2.36, .13), (-2.36, .62), (-2.10, .94), (-1.62, .94), (-1.36, .66), (-1.36, .13)]; frame = [(-2.46, .13), (-2.45, .66), (-2.13, 1.05), (-1.59, 1.05), (-1.25, .70), (-1.22, .13)]; ribs = (-.98, .02, 1.34, 2.34)
    m.prism('dark', core, 1.64, x=.68, sym=False)
    for x in ribs: m.prism('plate', frame, .055, x=x, sym=False, bevel=.020)
    for i, (a, b) in enumerate(zip(ribs, ribs[1:])):
        c, h = (a + b) / 2, (b - a) / 2 - .075; p = dict(sym=False, bevel=.014); clad(m, 'paint' if i == 1 else 'team', 90, (-1.355, .672), (-1.61, .935), h, .07, .05, shift=-c, **p); clad(m, 'paint', -90, (2.35, .64), (2.11, .93), h, .07, .05, shift=c, **p); clad(m, 'paint', -90, (2.36, .15), (2.36, .60), h, .06, .05, shift=c, **p); m.plate('paint', rect(2 * h, .44, .05, at=(c, -1.86)), .93, .99, .01, **p)
        if i != 1: clad(m, 'paint', 90, (-1.36, .15), (-1.36, .62), h, .06, .05, shift=-c, **p); m.box('dark', (h * 1.3, .03, .12), (c, -1.29, .44), sym=False, bevel=.008); m.box('glow', (h * 1.1, .03, .04), (c, -1.28, .44), sym=False)
    m.box('dark', (1.16, .05, .50), (.68, -1.34, .38), sym=False)
    for i in range(4): m.box('metal', (.265, .03, .46), (.68 + (i - 1.5) * .28, -1.31 + .012 * (i % 2), .37), sym=False, bevel=.008)
    m.box('glow', (.90, .03, .035), (.68, -1.275, .655), sym=False); m.box('orange', (1.10, .30, .010), (.68, -1.12, .145), sym=False); fan(m, (-.48, -1.86, .99), .15, rim='plate', high=.06); fan(m, (1.84, -1.86, .99), .15, rim='plate', high=.06); m.slats('metal', (.60, .28, .035), (.68, -1.86, 1.0), 5, frame='dark', sym=False)
    # fuel and weapons on the left
    for y in (-.62, -.24): m.lathe('white', [(0, 0), (.13, .02), (.165, .09), (.165, .74), (.13, .81), (0, .83)], (-2.36, y, .36), axis='x', sides=12, sym=False, smooth=40); m.cyl('orange', .170, .05, (-1.98, y, .36), axis='x', sides=12, sym=False)
    m.box('dark', (.70, .60, .10), (-1.95, -.43, .18), sym=False, bevel=.014); m.tube('rubber', [(-1.50, -.43, .30), (-1.36, -.30, .18), (-1.22, .06, .17)], .045, sides=7, sym=False, smooth=60); m.box('paint', (.16, .40, .30), (-1.50, -.43, .29), sym=False, bevel=.018)
    m.box('deep', (.72, .52, .12), (-1.98, .52, .24), sym=False, bevel=.018); first = m.count(); m.lathe('white', [(.05, 0), (.05, .52), (.038, .58)], (-2.10, .22, .36), axis='y', sides=9, sym=False, smooth=40); m.lathe('orange', [(.0385, .578), (.02, .66), (0, .69)], (-2.10, .22, .36), axis='y', sides=9, sym=False, smooth=50); m.box('dark', (.16, .10, .014), (-2.10, .30, .36), sym=False); last = m.count(); m.repeat(first, (.17, 0, 0), last=last); m.repeat(first, (.34, 0, 0), last=last)
    crate(m, (-2.12, 1.16, .14), (.36, .28, .24), 'plate', 8); crate(m, (-1.76, 1.24, .14), (.26, .24, .20), 'paint', -12); crate(m, (-2.10, 1.17, .38), (.24, .20, .16), 'orange', 20)
    m.mark('pad', (px, py, top)); m.mark('exit', (px, py, top)); m.mark('lamp', (px - 1.4, py + 1.0, .5)); m.mark('lamp', (px + 1.4, py - 1.0, .5)); m.mark('lamp', (.68, -1.1, .6)); m.mark('smoke', (-1.9, -1.8, 2.2)); m.mark('smoke', (1.6, -1.8, 1.0)); return done(m)


def al_repairpad():
    m = Model('al_repairpad', PALETTE, 27); base(m, 2.0, 2.0, .42, way=(-1.42, 1.42, -1.42))
    # the middle lies at ground level: painted frame, lights along the edges
    for s in (1, -1): panel(m, 'field', (0, 0, .024), (1, 0, 0), (0, 1, 0), [(x, s * y) for x, y in ((.78, 1.16), (1.14, .80), (1.14, .34), (.86, .34), (.86, .68), (.66, .88), (.30, .88), (.30, 1.16))], .012, mirror=True)
    for s in (1, -1): m.box('mark', (.34, .075, .010), (0, s * 1.02, .029))
    m.box('mark', (.075, .34, .010), (1.0, 0, .029), mirror=True)
    m.plate('dark', ring(.42, 8), .02, .034); m.plate('metal', ring(.36, 8), .03, .042, bevel=.004); m.slats('dark', (.40, .40, .014), (0, 0, .044), 6)
    for i in range(9): m.box('orange', (.10, .13, .012), (1.33, -1.20 + i * .32, .030), rot=(0, 0, 35), mirror=True)
    m.box('dark', (.06, 2.70, .06), (1.44, .10, .165), mirror=True, bevel=.01)
    for y in (-.75, .10, .95): m.box('glow', (.035, .62, .03), (1.435, y, .195), mirror=True)
    m.box('dark', (2.60, .06, .06), (0, -1.45, .165), bevel=.01); m.box('glow', (1.90, .035, .03), (0, -1.445, .195))
    # side stands
    y = .98; m.hull('paint', [(x, y + s * (.55 - (z > .3) * .05), z) for s in (-1, 1) for x, z in ((1.56, .13), (1.90, .13), (1.60, .42), (1.90, .34), (1.74, .46))], mirror=True, bevel=.020); m.box('plate', (.20, .70, .04), (1.73, y, .455), rot=(0, 12, 0), mirror=True, bevel=.010)
    m.box('dark', (.05, .60, .12), (1.575, .98, .30), rot=(0, 8, 0), mirror=True, bevel=.008); m.box('glow', (.04, .50, .035), (1.565, .98, .31), rot=(0, 8, 0), mirror=True)
    # two arms
    for s in (1, -1):
        m.plate('plate', ring(.29), .13, .30, .04, at=(s * 1.70, -.34, 0), sym=False, bevel=.018)
        b = robot_arm(m, 'arm', s, (1.70, -.34, .30), (1.64, -.98, 1.50), (1.06, -.14, 1.66), 1.95, (12, 8)); k = dict(part=b, sym=False); w = V((s * 1.06, -.14, 1.66)); d = V((-s * .42, .30, -.86)).normalized(); e = w + d * .04
        m.tube('gun', [e, e + d * .26], .095, sides=10, **k); m.tube('orange', [e + d * .23, e + d * .29], .105, sides=10, **k); m.tube('metal', [e + d * .28, e + d * .47], [.055, .032], sides=8, **k); m.tube('glow', [e + d * .46, e + d * .51], .032, sides=7, **k); m.mark('spark', e + d * .54, b, aim=tuple(d))
    # control booth in one corner, tool rack in the other
    m.hull('paint', [(x, y, z) for x, y, z in ((.74, -1.92, .13), (1.62, -1.92, .13), (.74, -1.54, .13), (1.62, -1.54, .13), (.74, -1.92, .62), (1.62, -1.92, .62), (.74, -1.50, .60), (1.62, -1.50, .60), (.80, -1.88, 1.04), (1.56, -1.88, 1.04), (.80, -1.60, 1.04), (1.56, -1.60, 1.04))], sym=False, bevel=.020)
    panel(m, 'glass', (1.18, -1.503, .63), (-1, 0, 0), (0, -.095, .40), [(-.40, 0), (.40, 0), (.345, .38), (-.345, .38)], .018, sym=False); panel(m, 'glass', (.742, -1.71, .63), (0, -1, 0), (.055, 0, .40), [(-.17, 0), (.17, 0), (.13, .38), (-.10, .38)], .014, sym=False); m.box('glow', (.66, .03, .035), (1.18, -1.495, .60), sym=False)
    m.plate('plate', rect(.92, .46, .07, at=(1.18, -1.73)), 1.03, 1.09, .012, sym=False, bevel=.012); m.plate('team', rect(.76, .32, .05, at=(1.18, -1.73)), 1.085, 1.11, sym=False, bevel=.006); m.cyl('dark', .06, .04, (1.46, -1.73, 1.10), sides=10, sym=False); b = m.part('beacon', 'spin', (1.46, -1.73, 1.15), value=.8); m.cyl('amber', .048, .07, (1.46, -1.73, 1.135), r2=.034, sides=9, part=b, sym=False); m.box('dark', (.03, .085, .08), (1.495, -1.73, 1.17), part=b, sym=False)
    m.box('dark', (1.10, .30, .06), (-1.12, -1.74, .17), sym=False, bevel=.01)
    for x in (-1.62, -1.12, -.62): m.box('plate', (.05, .30, .62), (x, -1.76, .46), sym=False, bevel=.010)
    for z in (.44, .74): m.box('dark', (1.00, .28, .035), (-1.12, -1.76, z), sym=False)
    crate(m, (-1.38, -1.75, .46), (.32, .22, .20), 'plate'); crate(m, (-.88, -1.75, .46), (.30, .22, .16), 'orange'); crate(m, (-1.36, -1.75, .20), (.34, .22, .20), 'paint'); crate(m, (-.86, -1.75, .20), (.32, .22, .18), 'plate'); tyre(m, (-1.38, -1.75, .81), .155, .10, part=0, lugs=8, rot=(0, -90, 0), mirror=False, rim='metal', hub='dark'); m.lathe('metal', [(.13, 0), (.13, .03), (.07, .035), (.07, .10), (.13, .105), (.13, .135), (0, .135)], (-.88, -1.75, .76), sides=12, sym=False, smooth=20)
    for x in (-.40, -.24): m.lathe('white', [(.065, 0), (.065, .42), (.04, .48), (.02, .49), (.02, .54), (0, .54)], (x, -1.76, .14), sides=10, sym=False, smooth=40); m.cyl('orange', .068, .05, (x, -1.76, .42), sides=10, sym=False)
    m.box('dark', (.32, .03, .04), (-.32, -1.69, .46), sym=False)
    m.mark('pad', (0, 0, .03)); m.mark('lamp', (1.4, .6, .4)); m.mark('lamp', (-1.4, .6, .4)); m.mark('smoke', (1.2, -1.7, 1.1)); m.mark('smoke', (-1.1, -1.7, .9)); return done(m)


MODELS = {'al_tank': (al_tank, 768), 'al_hq': (al_hq, 1024), 'al_scout': (al_scout, 512), 'al_barracks': (al_barracks, 1024), 'al_worker': (al_worker, 768), 'al_aa': (al_aa, 768), 'al_repair': (al_repair, 768), 'al_artillery': (al_artillery, 768), 'al_railgun': (al_railgun, 768),
          'al_heli': (al_heli, 512), 'al_fighter': (al_fighter, 512), 'al_turret': (al_turret, 512), 'al_aaturret': (al_aaturret, 512), 'al_beam': (al_beam, 768),
          'al_power': (al_power, 1024), 'al_radar': (al_radar, 1024), 'al_refinery': (al_refinery, 1024),
          'al_factory': (al_factory, 1024), 'al_lab': (al_lab, 1024), 'al_airpad': (al_airpad, 1024), 'al_repairpad': (al_repairpad, 1024)}

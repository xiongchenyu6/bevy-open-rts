"""Chaos: grown, not built. Overlapping laminated shells, bone horns and tips, dark flesh in the joints, teal crystals. Metres, x right, y forward, z up."""
from kit import *

# Beside the kit's keys: root (brightness where a growth layer begins and ends), tip (the same from the root to the end of a limb), rings (distance in metres, strength), fibre (strength of lines along the growth),
# edge (colour, width, strength of the paler border), cells (size in metres, strength of a hide of small plates), plasma (scale, width, glow of clouds of light in the surface, glow of the rest), core (glow at the foot and at the point of a crystal, or in the middle and at the rim of a light).
PALETTE = {
    'shell': dict(colour='#3f2459', second='#4e2652', rough=.19, wear=.12, worn='#bda4e0', dirt='#4b3a48', grain=.55, dust=.12, root=(.58, 1.16), rings=(.055, .08), fibre=.26, edge=('#a78bd0', .085, .50)),
    'mauve': dict(colour='#7d6498', second='#8c698f', rough=.30, wear=.12, worn='#dccdf0', dirt='#5b4650', grain=.55, dust=.14, root=(.66, 1.14), rings=(.055, .07), fibre=.24, edge=('#d3c0ea', .07, .45)),
    'team': dict(colour='#dcdcdc', team=1., rough=.24, wear=.12, worn='#d6cbe4', dirt='#5b4650', grain=.35, dust=.08, root=(.74, 1.06), rings=(.055, .05), fibre=.13, edge=('#ffffff', .05, .30)),
    'bone': dict(colour='#d9ccb0', second='#cab798', rough=.40, wear=.35, worn='#fff6e0', dirt='#6b4f3f', grain=.55, dust=.08, tip=(.60, 1.14), rings=(.042, .30), fibre=.10),
    'flesh': dict(colour='#3a2540', second='#4c2c40', rough=.42, wear=.20, worn='#7a5a7c', dirt='#241a1e', grain=.80, dust=.08, rings=(.075, .30), fibre=.07, cells=(.045, .22)),
    'vein': dict(colour='#33223f', rough=.38, wear=.15, worn='#7a5a7c', dirt='#241a1e', grain=.60, dust=.05, veins=(2.6, .013), light='#2fe0c0', cells=(.055, .25), core=(.42, .42)),
    'sac': dict(colour='#0b6a5e', second='#128a70', rough=.14, wear=0., dirt='#0b2f30', grain=.80, dust=0., plasma=(2.6, .12, .26, .04), light='#5fe8cc', tip=(1.15, .60)),
    'orb': dict(colour='#0b7f7c', second='#13a090', rough=.05, wear=0., dirt='#07343a', grain=.50, dust=0., dirty=.2, plasma=(2.2, .12, .20, .035), light='#4fe6ca'),
    'mound': dict(colour='#45364b', second='#57445a', rough=.62, wear=.35, worn='#a893ac', dirt='#54403c', grain=.70, dust=.20, root=(.70, 1.16), cells=(.062, .42), edge=('#a08aa8', .055, .50)),
    'crystal': dict(colour='#0f8c7e', glow=.11, rough=.08, wear=.60, worn='#a4ffee', grain=.40, dust=0., tip=(.80, 1.22), fibre=.13, core=(1.7, .5)),
    'crystal_d': dict(colour='#084a56', glow=.05, rough=.08, wear=.60, worn='#5fe6d4', grain=.40, dust=0., tip=(.80, 1.30), fibre=.13, core=(2.2, .4)),
    'crystal_l': dict(colour='#3fdcc0', glow=.24, rough=.08, wear=.60, worn='#e6fff9', grain=.35, dust=0., tip=(.85, 1.15), fibre=.12, core=(1.5, .6)),
    'glow': dict(colour='#2fe8c6', glow=.49, rough=.4, wear=0., grain=0., dust=0., dirty=0., tip=(1.12, .22), core=(1.10, .20)),
    'ore': dict(colour='#e3a22c', second='#f0c04a', rough=.30, metal=.5, wear=.6, worn='#fff0b0', dirt='#6b4a1e', grain=.6, dust=0.),
}
TAU, UP = 2 * math.pi, V((0, 0, 1))


class Grown(Model):
    """A model whose shells know how they grew. Every vertex carries: metres along the growth, metres across, metres to the border, share of the whole length, age of its layer (0 root, 1 edge)."""
    REST = (0., 0., 1., .5, .8)

    def __init__(self, name, seed=1, coarse=1.):
        super().__init__(name, PALETTE, seed); self.coarse = coarse  # coarse: larger pattern for buildings

    def shade(self, me, dirt, ground, top):
        super().shade(me, dirt, ground, top)
        data = np.vstack([s['grow'] if s.get('grow') is not None else np.tile(self.REST, (len(s['mesh'].vertices), 1)) for s in self.solids]).astype(np.float32)
        for name, part in (('grow', data[:, :3]), ('age', np.c_[data[:, 3:], data[:, 3] * 0])): me.attributes.new(name, 'FLOAT_VECTOR', 'POINT').data.foreach_set('vector', part.reshape(-1))
        for name, mat in zip(self.names, me.materials):
            r = self.palette[name]; light, sockets = self.passes[mat.name]; n, l = mat.node_tree.nodes, mat.node_tree.links
            if not isinstance(sockets[0], bpy.types.NodeSocket) or not {'root', 'tip', 'rings', 'fibre', 'edge', 'core', 'cells', 'plasma'} & set(r): continue
            def node(kind, inputs=(), **attributes):
                q = n.new('ShaderNode' + kind)
                for a, b in attributes.items(): setattr(q, a, b)
                for a, b in (inputs.items() if isinstance(inputs, dict) else enumerate(inputs)):
                    if isinstance(b, bpy.types.NodeSocket): l.new(b, q.inputs[a])
                    else: q.inputs[a].default_value = b
                return q
            m = lambda op, *a: node('Math', a, operation=op).outputs[0]
            ramp = lambda a, lo, hi, x=0., y=1.: node('MapRange', {'Value': a, 'From Min': lo, 'From Max': hi, 'To Min': x, 'To Max': y}, interpolation_type='SMOOTHSTEP').outputs[0]
            noise = lambda v, scale, detail=2.: node('TexNoise', {'Vector': v, 'Scale': scale, 'Detail': detail}).outputs[0]
            split = lambda name: node('SeparateXYZ', [node('Attribute', attribute_name=name).outputs['Vector']]).outputs[:]
            along, across, border = split('grow'); share, layer, _ = split('age'); at = node('NewGeometry').outputs['Position']; k = self.coarse; value = None
            times = lambda a, b: b if a is None else m('MULTIPLY', a, b)
            if 'root' in r: value = times(value, m('MULTIPLY', ramp(layer, 0., 1., *r['root']), ramp(layer, .88, 1., 1., 1.30)))
            if 'tip' in r: value = times(value, ramp(share, 0., 1., *r['tip']))
            fibres = noise(node('CombineXYZ', [m('MULTIPLY', across, 30. / k), m('MULTIPLY', along, 2.2 / k), m('MULTIPLY', noise(at, 1.3, 0.), 2.)]).outputs[0], 1., 3.)
            if 'fibre' in r: value = times(value, ramp(fibres, .32, .68, 1 - r['fibre'], 1 + r['fibre'] * .7))
            if 'rings' in r:
                gap, strength = r['rings']; wave = m('FRACT', m('ADD', m('MULTIPLY', along, 1 / (gap * k)), m('MULTIPLY', noise(at, 5. / k), 1.6)))
                value = times(value, m('ADD', 1 - strength * .62, m('MULTIPLY', m('MULTIPLY', ramp(wave, 0., .30), ramp(wave, 1., .86, .35, 1.)), strength)))
            if 'cells' in r:
                size, strength = r['cells']; warp = node('VectorMath', [at, node('VectorMath', [node('TexNoise', {'Vector': at, 'Scale': .5 / (size * k)}).outputs[1], (size * k * .9,) * 3], operation='MULTIPLY').outputs[0]], operation='ADD').outputs[0]; cell = lambda out, **f: node('TexVoronoi', {'Vector': warp, 'Scale': 1 / (size * k)}, **f).outputs[out]
                value = times(value, m('MULTIPLY', ramp(cell('Distance', feature='DISTANCE_TO_EDGE'), .0, .20, 1 - strength, 1.04), ramp(node('SeparateColor', [cell('Color')]).outputs[0], 0., 1., 1 - strength * .32, 1 + strength * .32)))
            paint = node('HueSaturation', {'Color': sockets[0], 'Value': value}).outputs[0] if value is not None else sockets[0]
            if 'edge' in r:
                colour, width, strength = r['edge']; q = n.new('ShaderNodeMix'); q.data_type = 'RGBA'; q.clamp_factor = True
                l.new(m('MULTIPLY', m('MULTIPLY', ramp(border, width * k, 0.), strength), ramp(fibres, .30, .62, .35, 1.)), q.inputs[0]); l.new(paint, q.inputs[6]); q.inputs[7].default_value = (*srgb(colour), 1); paint = q.outputs[2]
            if 'plasma' in r:
                scale, width, power, base = r['plasma']; threads = ramp(m('ABSOLUTE', m('SUBTRACT', noise(at, scale, 2.5), .5)), width, 0.)
                q = n.new('ShaderNodeMix'); q.data_type = 'RGBA'; q.clamp_factor = True; l.new(threads, q.inputs[0]); l.new(paint, q.inputs[6]); q.inputs[7].default_value = (*srgb(r['light']), 1); paint = q.outputs[2]
                q = node('SeparateColor', [sockets[1]]).outputs; sockets[1] = node('CombineColor', [q[0], q[1], m('ADD', base, m('MULTIPLY', threads, power))]).outputs[0]
            if 'core' in r: q = node('SeparateColor', [sockets[1]]).outputs; sockets[1] = node('CombineColor', [q[0], q[1], m('MULTIPLY', q[2], m('MULTIPLY', ramp(share, 0., 1., *r['core']), ramp(fibres, .35, .70, .6, 1.5)))]).outputs[0]
            sockets[0] = paint


# ---- numbers and curves
def mix(a, b, t): return a + (b - a) * t


def val(f, *x): return f(*x) if callable(f) else f


def prof(*keys):
    """A smooth function through (x, value) points that never overshoots."""
    keys = sorted(keys); x, y = [k[0] for k in keys], [k[1] for k in keys]; n = len(x); d = [(y[i + 1] - y[i]) / (x[i + 1] - x[i]) for i in range(n - 1)]
    m = [d[0]] + [0. if d[i - 1] * d[i] <= 0 else 2 * d[i - 1] * d[i] / (d[i - 1] + d[i]) for i in range(1, n - 1)] + [d[-1]]
    def f(q):
        q = min(max(q, x[0]), x[-1]); i = max(k for k in range(n - 1) if x[k] <= q); h = x[i + 1] - x[i]; u = (q - x[i]) / h
        return (1 + 2 * u) * (1 - u) ** 2 * y[i] + u * (1 - u) ** 2 * h * m[i] + u * u * (3 - 2 * u) * y[i + 1] + u * u * (u - 1) * h * m[i + 1]
    return f


def spline(points, t):
    """Point at t = 0..1 on a smooth curve through the points."""
    p = [V(q) for q in points]; n = len(p) - 1; t = min(max(t, 0.), 1.) * n; i = min(int(t), n - 1); u = t - i; a, b = p[i], p[i + 1]
    if n == 1: return a.lerp(b, u)
    d0 = (p[i + 1] - p[i - 1]) / 2 if i else 2 * (b - a) - (p[2] - p[0]) / 2
    d1 = (p[i + 2] - p[i]) / 2 if i < n - 1 else 2 * (b - a) - (p[n] - p[n - 2]) / 2
    return a * ((1 + 2 * u) * (1 - u) ** 2) + d0 * (u * (1 - u) ** 2) + b * (u * u * (3 - 2 * u)) + d1 * (u * u * (u - 1))


def polar(r, degrees, z=0.): return V((r * math.cos(math.radians(degrees)), r * math.sin(math.radians(degrees)), z))


# ---- surfaces that plates, seams and thorns lie on
class Skin:
    """at(s, t) is a point, look(s, t) says roughly where the outer side faces."""
    def __init__(self, at, look): self.at, self.look = at, look

    def normal(self, s, t, e=2e-3):
        d = (self.at(s + e, t) - self.at(s - e, t)).cross(self.at(s, t + e) - self.at(s, t - e)); look = V(self.look(s, t))
        if d.length < 1e-10: return look.normalized()
        d.normalize(); return d if d.dot(look) > 0 else -d

    def on(self, s, t, off=0.): return self.at(s, t) + self.normal(s, t) * off

    def cross(self):
        """The same surface with s across (0..1 from t = -1 to 1) and t along (-1..1)."""
        return Skin(lambda s, t: self.at((t + 1) / 2, 2 * s - 1), lambda s, t: self.look((t + 1) / 2, 2 * s - 1))

    def back(self, thick):
        """The other side of a plate of this thickness."""
        return Skin(lambda s, t: self.on(s, t, -thick), lambda s, t: -V(self.look(s, t)))


def petal(path, width, face=(0, 0, 1), arch=.3, keel=0.):
    """Skin around a middle line: s = 0..1 along `path`, t = -1..1 across (t > 0 is right, seen along the path with `face` up). width: half width, number or function of s, or a pair for both sides.
    face: where the outer side looks. arch: how far the edges bend back, keel: height of the ridge in the middle, both in half widths. All may be functions of s."""
    pair = isinstance(width, tuple)
    def at(s, t):
        d = (spline(path, min(s + 1e-3, 1)) - spline(path, max(s - 1e-3, 0))).normalized(); n = V(val(face, s)); n = (n - d * n.dot(d)).normalized()
        k = max(val(width[t > 0] if pair else width, s), .003); q = abs(t); return spline(path, s) + d.cross(n) * t * k - n * k * (val(arch, s) * q * q + val(keel, s) * q)
    return Skin(at, lambda s, t: val(face, s))


def body(*keys):
    """Skin of a long rounded body. keys: (y, half width, z of the widest line, height above it, depth below it). s = y in metres, t = 0 on top, 1 at the right side line, 2 below."""
    w, z, h, d = (prof(*[(k[0], k[i]) for k in keys]) for i in (1, 2, 3, 4))
    def at(y, t):
        c, s = math.cos(t * math.pi / 2), math.sin(t * math.pi / 2); return V((w(y) * s, y, z(y) + (h(y) if c > 0 else d(y)) * c))
    return Skin(at, lambda y, t: (math.sin(t * math.pi / 2), 0, math.cos(t * math.pi / 2)))


def round_(radius, height, at=(0, 0, 0)):
    """Skin around the z axis: s = 0..1 outwards, t = -1..1 from the back over the right side to the front. radius(degrees), height(s)."""
    return Skin(lambda s, t: V(at) + polar(val(radius, 90 * t) * s, 90 * t, val(height, s)), lambda s, t: UP)


# ---- solids
def raw(m, material, verts, faces, part=0, mirror=False, smooth=60, grow=None):
    """Adds a surface as it is: the order of the corners says where it looks. For open shells. grow: what Grown keeps for every vertex."""
    P = [V(p) for p in verts]; faces = [f for f in ([i for k, i in enumerate(f) if (P[i] - P[f[k - 1]]).length > 1e-5] for f in faces) if len(f) > 2]  # corners that fall together would make triangles without area
    used = sorted({i for f in faces for i in f}); new = {i: k for k, i in enumerate(used)}
    me = bpy.data.meshes.new('s'); me.from_pydata([tuple(verts[i]) for i in used], [], [[new[i] for i in f] for f in faces])
    bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.triangulate(bm, faces=bm.faces, quad_method='BEAUTY', ngon_method='BEAUTY'); bm.to_mesh(me); bm.free()
    m.solids.append(dict(mesh=me, material=m.names.index(material), part=part, half=mirror, middle=False, smooth=smooth, flag=0, twin=None, grow=None if grow is None else np.array([grow[i] for i in used], float)))


def plate(m, material, skin, s=(0, 1), t=(-1, 1), n=(10, 6), off=0., thick=.03, inner=None, rim=None, lip=None, bare='', turns=3, steps=None, bands=None, part=0, mirror=False, smooth=75):
    """A shell plate on a skin. s, t: limits, each a number or a function of the other coordinate as 0..1. off: distance from the skin, number or f(u, v).
    inner: material of the back (None: nobody sees it). rim: material of the rolled border, or one per border {'t0': ...}; lip: its radius (number or f(u, v)); bare: borders without one ('s0 s1 t0 t1' or 'all').
    steps: (count or places, height) lays the shell in overlapping growth layers along s. bands: [(end, material), ...] changes the material along s. thick: number or f(u)."""
    if bare == 'all': bare = 's0 s1 t0 t1'
    R, C = n
    cuts = [0.] + (list(steps[0]) if isinstance(steps[0], (list, tuple)) else [a / steps[0] for a in range(1, steps[0])]) + [1.] if steps else [0., 1.]; rows = []
    for a, b in zip(cuts, cuts[1:]): q = max(1, round(R * (b - a))); rows += [(mix(a, b, i / q), steps[1] * i / q if steps else 0.) for i in range(q + 1)]
    cols = [j / C for j in range(C + 1)]
    if mirror and 't0' in bare: cols.insert(1, .02)  # lies flat across the middle line, so that both halves meet without a crease
    R, C = len(rows) - 1, len(cols) - 1; B, N, H = [], [], []
    for u, h in rows:
        a, b, c = [], [], []
        for v in cols:
            x, y = mix(val(s[0], v), val(s[1], v), u), mix(val(t[0], u), val(t[1], u), v); k = skin.normal(x, y); a.append(skin.at(x, y) + k * val(off, u, v)); b.append(k); c.append(h)
        B.append(a); N.append(b); H.append(c)
    # way along, way across; where a plate runs out in a point it gets thin (`deep`: thickness of a row)
    A = [[0.] * (C + 1) for _ in rows]; W = [[0.] * (C + 1) for _ in rows]
    for i in range(1, R + 1): A[i] = [A[i - 1][j] + (B[i][j] - B[i - 1][j]).length for j in range(C + 1)]
    for i in range(R + 1):
        for j in range(1, C + 1): W[i][j] = W[i][j - 1] + (B[i][j] - B[i][j - 1]).length
    slim = [max(.1, min(1., W[i][C] * (2 if mirror and 't0' in bare else 1) / (2.2 * val(thick, rows[i][0])))) for i in range(R + 1)]; deep = lambda i: val(thick, rows[i][0]) * slim[i]; H = [[h * q for h in row] for row, q in zip(H, slim)]; P = [[p + k * h for p, k, h in zip(*row)] for row in zip(B, N, H)]
    grow = lambda i, j, near=None: (A[i][j], W[i][j] - W[i][C] / 2, min([1.] + [d for e, d in (('t0', W[i][j]), ('t1', W[i][C] - W[i][j]), ('s0', A[i][j]), ('s1', A[R][j] - A[i][j])) if e not in bare]) if near is None else near, rows[i][0], H[i][j] / steps[1] if steps else rows[i][0])
    G = [grow(i, j) for i in range(R + 1) for j in range(C + 1)]
    turned = sum((B[min(i + 1, R)][j] - B[max(i - 1, 0)][j]).cross(B[i][min(j + 1, C)] - B[i][max(j - 1, 0)]).dot(N[i][j]) for i in range(R + 1) for j in range(C + 1)); ahead = lambda faces, yes: faces if yes else [f[::-1] for f in faces]
    kind = lambda u: next((k for end, k in bands if u <= end), bands[-1][1]) if bands else material
    quad = lambda i, j: [i * (C + 1) + j, (i + 1) * (C + 1) + j, (i + 1) * (C + 1) + j + 1, i * (C + 1) + j + 1]; level = lambda i: abs(rows[i + 1][0] - rows[i][0]) > 1e-9; sort = {}
    for i in range(R): sort.setdefault(kind((rows[i][0] + rows[i + 1][0]) / 2 - (0 if level(i) else 1e-3)), []).extend(quad(i, j) for j in range(C))
    for k, faces in sort.items(): raw(m, k, [p for row in P for p in row], ahead(faces, turned > 0), part, mirror, smooth, G)
    if inner: raw(m, inner if isinstance(inner, str) else material, [p - k * deep(i) for i in range(R + 1) for p, k in zip(B[i], N[i])], ahead([quad(i, j) for i in range(R) if level(i) for j in range(C)], turned < 0), part, mirror, smooth, G)
    # the border, once around
    long = lambda i: sum((P[i][j + 1] - P[i][j]).length for j in range(C)) > .03
    loop = [(i, 0, 't0') for i in range(R)] + [(R, j, 's1') for j in range(C) if j == 0 or long(R)] + [(i, C, 't1') for i in range(R, 0, -1)] + [(0, j, 's0') for j in range(C, 0, -1) if j == C or long(0)]
    out = {'t0': lambda i, j: P[i][0] - P[i][1], 't1': lambda i, j: P[i][C] - P[i][C - 1], 's0': lambda i, j: P[0][j] - P[1][j], 's1': lambda i, j: P[R][j] - P[R - 1][j]}
    verts, sort, q, count, G = [], {}, turns + 1, len(loop), []
    for k, (i, j, e) in enumerate(loop):
        b = V(); w = deep(i) + H[i][j]; g = N[i][j]
        for name in {e, loop[k - 1][2]}:
            if name not in bare: d = out[name](i, j); d = d - g * d.dot(g); b += d.normalized()
        b = b.normalized() if b.length > 1e-6 else g; r = max(val(lip, rows[i][0], cols[j]) * slim[i] if lip else 0., w / 2); a0 = -math.acos(min(1., w / 2 / r)); a1 = math.pi - a0 if inner else math.pi * .75
        for h in range(q): a = mix(a0, a1, h / turns); verts.append(P[i][j] - g * w / 2 + (g * math.cos(a) + b * math.sin(a)) * r); G.append(grow(i, j, 0.))
        l = (k + 1) % count; u = (rows[i][0] + rows[loop[l][0]][0]) / 2
        if e not in bare: sort.setdefault((rim.get(e) if isinstance(rim, dict) else rim) or kind(u), []).extend([k * q + h, l * q + h, l * q + h + 1, k * q + h + 1] for h in range(turns))
    for k, faces in sort.items(): raw(m, k, verts, ahead(faces, turned < 0), part, mirror, 70, G)


def leaf(m, skin, gap=.10, end=.6, n=(12, 3), thick=.05, lip=.03, inner='shell', light='glow', part=0, mirror=False, **k):
    """A petal of two halves that part around a sunken strip of light and close at the share `end` of its length."""
    slit = lambda u: gap * max(0., 1 - (u / end) ** 2)
    for q in (-1, 1): plate(m, 'shell', skin, (0, 1), (lambda u: q * slit(u), q), n, 0., thick, inner, {'t0': 'mauve', 't1': 'mauve', 's1': 'bone'}, lambda u, v: lip * (.62 if v < .5 else 1.), 's0', 2, part=part, mirror=mirror, **k)
    plate(m, light, skin, (0, end), (lambda u: -slit(u * end) - .02, lambda u: slit(u * end) + .02), (7, 1), -.012, bare='all', part=part, mirror=mirror)


def ridge(m, material, skin, line, r=.02, off=0., n=12, high=.7, taper=.18, sides=4, part=0, mirror=False):
    """A half-round strand on a skin along `line`, points (s, t): bone ridges, glowing seams."""
    P = [V((*q, 0)) for q in line]; at = [spline(P, i / n) for i in range(n + 1)]; N = [skin.normal(q.x, q.y) for q in at]; X = [skin.at(q.x, q.y) + k * off for q, k in zip(at, N)]; verts, G, way = [], [], 0.
    for i, (x, k) in enumerate(zip(X, N)):
        way += (x - X[i - 1]).length if i else 0.; G += [(way, r * h if not callable(r) else .02 * h, 1., i / n, .8) for h in range(sides + 1)]
        d = (X[min(i + 1, n)] - X[max(i - 1, 0)]).normalized(); w = d.cross(k); g = i / n; b = val(r, g) * (max(.12, min(1., g / taper, (1 - g) / taper)) ** .6 if taper else 1.)
        verts += [x - k * .004 + (w * math.cos(math.pi * h / sides) + k * math.sin(math.pi * h / sides) * high) * b for h in range(sides + 1)]
    q = sides + 1; raw(m, material, verts, [[i * q + h, (i + 1) * q + h, (i + 1) * q + h + 1, i * q + h + 1] for i in range(n) for h in range(sides)], part, mirror, 70, G)


def limb(m, material, path, radius, n=8, sides=8, flat=1., wide=(0, 0, 1), ribs=None, caps=(False, True), part=0, mirror=False, smooth=70, bands=None):
    """A round body along a curve: horns, ribs, necks, legs. radius: number or function of s; flat: thickness across the `wide` direction; ribs: (how many, how deep)."""
    X = [spline(path, i / n) for i in range(n + 1)]; verts, G, way, whole = [], [], 0., sum((spline(path, (i + 1) / n) - spline(path, i / n)).length for i in range(n))
    for i, p in enumerate(X):
        way += (p - X[i - 1]).length if i else 0.; s = i / n; G += [(way, max(val(radius, s), .003) * abs((TAU * (k + .5) / sides) - math.pi), whole - way, s, .3 + .7 * s) for k in range(sides)]; d = (X[min(i + 1, n)] - X[max(i - 1, 0)]).normalized(); u = V(val(wide, s)); u = (u - d * u.dot(d)).normalized(); w = d.cross(u); r = max(val(radius, s), .003) * (1 + ribs[1] * math.cos(TAU * ribs[0] * s) if ribs else 1)
        verts += [p + (u * math.cos(TAU * (k + .5) / sides) + w * math.sin(TAU * (k + .5) / sides) * val(flat, s)) * r for k in range(sides)]
    ring = lambda i: [[i * sides + k, i * sides + (k + 1) % sides, (i + 1) * sides + (k + 1) % sides, (i + 1) * sides + k] for k in range(sides)]; sort = {}
    for i in range(n): sort.setdefault(next(k for end, k in bands if (i + .5) / n <= end) if bands else material, []).extend(ring(i))
    first, last = list(sort)[0], list(sort)[-1]
    if caps[0]: sort[first].append(list(range(sides))[::-1])
    if caps[1]: sort[last].append(list(range(n * sides, n * sides + sides)))
    for k, faces in sort.items(): raw(m, k, verts, faces, part, mirror, smooth, G)


def horn(m, path, r, tip=.006, power=.8, material='bone', **k):
    """A horn or claw: thick at the root, pointed at the end."""
    k.setdefault('caps', (False, False)); limb(m, material, path, lambda s: tip + (r - tip) * max(0., 1 - s) ** power, **k)


def thorns(m, skin, line, length, r, lean=(0, 0, 0), material='bone', sides=5, part=0, mirror=False):
    """Small spikes that stand on a skin at the points (s, t) of `line`; lean bends them over. length: number or function of 0..1 along the line."""
    for i, (s, t) in enumerate(line):
        l = val(length, i / max(1, len(line) - 1)); p, k = skin.at(s, t), skin.normal(s, t); q = p + k * l + V(lean) * l; horn(m, [p - k * r * .4, p.lerp(q, .5) + k * l * .12, q], r, n=3, sides=sides, material=material, part=part, mirror=mirror)


def pore(m, skin, s, t, r=.03, ring='flesh', light='glow', long=1., sides=8, part=0, mirror=False, off=0.):
    """A glowing breathing hole with a low lip; long stretches it along s."""
    p, k = skin.on(s, t, off), skin.normal(s, t); d = skin.at(s + .01, t) - skin.at(s - .01, t); d = (d - k * d.dot(k)).normalized(); w = d.cross(k); verts = []
    for q, h in ((1.42, -.10), (1.24, .26), (1.04, .24), (.92, .04)): verts += [p + (d * math.cos(TAU * i / sides) * (long + q - 1) + w * math.sin(TAU * i / sides) * q) * r + k * r * h for i in range(sides)]
    raw(m, ring, verts, [[a * sides + i, (a + 1) * sides + i, (a + 1) * sides + (i + 1) % sides, a * sides + (i + 1) % sides] for a in range(3) for i in range(sides)], part, mirror, 80); raw(m, light, verts[-sides:] + [p + k * r * .10], [[(i + 1) % sides, i, sides] for i in range(sides)], part, mirror, 80, [(r, 0, 1, 1, .8)] * sides + [(0, 0, 1, 0, .8)])


def lathe(m, material, profile, at=(0, 0, 0), axis='z', sides=16, rot=None, part=0, mirror=False, smooth=60, caps=(False, True), inside=False):
    """The kit's lathe with growth data: (radius, height) points turned around an axis. inside: seen from the axis, like a cup."""
    turn = Matrix.Translation(V(at)) @ (Euler([math.radians(a) for a in rot]).to_matrix().to_4x4() if rot else Matrix()) @ Euler([math.radians(a) for a in {'z': (0, 0, 0), 'y': (-90, 0, 0), 'x': (0, 90, 0)}[axis]]).to_matrix().to_4x4()
    ring = [(0., profile[0][1])] + list(profile) + [(0., profile[-1][1])]; rows = profile if sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(ring, ring[1:] + ring[:1])) > 0 else profile[::-1]; n = sides; verts, G, way = [], [], 0.
    for i, (r, h) in enumerate(rows):
        way += math.hypot(r - rows[i - 1][0], h - rows[i - 1][1]) if i else 0.; r = max(r, .002); verts += [turn @ V((r * math.cos(TAU * (k + .5) / n), r * math.sin(TAU * (k + .5) / n), h)) for k in range(n)]; G += [(way, r * abs(TAU * (k + .5) / n - math.pi), 1., i / (len(rows) - 1), .8) for k in range(n)]
    faces = [[i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k] for i in range(len(rows) - 1) for k in range(n)] + ([] if inside else [list(range(n))[::-1]] * bool(caps[0]) + [list(range(len(verts) - n, len(verts)))] * bool(caps[1] and rows[-1][0] > .004)); raw(m, material, verts, [f[::-1] for f in faces] if inside else faces, part, mirror, smooth, G)


def disc(m, material, r, at, sides=24, part=0, lift=0.):
    """A flat round floor that looks up; lift raises the middle."""
    n = sides; raw(m, material, [V(at) + polar(r, 360 * i / n) for i in range(n)] + [V(at) + V((0, 0, lift))], [[i, (i + 1) % n, n] for i in range(n)], part, False, 80, [(r, 0, 1, 1, .8)] * n + [(0, 0, 1, 0, .8)])


def gem(m, at, to, r, sides=6, neck=.45, belly=.30, shoulder=.70, top=.84, turn=0., seed=0, part=0, mirror=False):
    """A crystal: uneven sides, facets of different brightness, a point that sits beside the middle."""
    a, b = V(at), V(to); d = b - a; u = d.orthogonal().normalized(); w = d.normalized().cross(u); rnd = random.Random(seed + 7); wide = [rnd.uniform(.86, 1.12) for _ in range(sides)]; high = [rnd.uniform(-.07, .07) for _ in range(sides)]
    ring = lambda q, k, h=0.: [a + d * (q + h * high[i]) + (u * math.cos(TAU * (i + turn) / sides) + w * math.sin(TAU * (i + turn) / sides)) * r * k * wide[i] for i in range(sides)]
    verts = ring(0, neck) + ring(belly, 1, .8) + ring(shoulder, top, 1.6) + [b + (u * rnd.uniform(-.2, .2) + w * rnd.uniform(-.2, .2)) * r]; kinds = {'crystal': [], 'crystal_d': [], 'crystal_l': []}
    G = [(d.length * q, r * (i % sides), 1., q, .8) for i, q in enumerate([0.] * sides + [belly] * sides + [shoulder] * sides + [1.])]
    for i in range(sides):
        j = (i + 1) % sides; tone = ('crystal', 'crystal_l', 'crystal_d', 'crystal', 'crystal_d', 'crystal_l', 'crystal_d', 'crystal')
        kinds['crystal_d' if i % 2 else 'crystal'].append([i, j, sides + j, sides + i]); kinds[tone[i % 8]].append([sides + i, sides + j, 2 * sides + j, 2 * sides + i]); kinds[tone[(i + 4) % 8]].append([2 * sides + i, 2 * sides + j, 3 * sides])
    for material, faces in kinds.items():
        if faces: raw(m, material, verts, faces, part, mirror, 5, G)


def cluster(m, at, normal, r, count=4, seed=1, length=3.2, part=0, mirror=False):
    """Crystals that grow out of one spot."""
    p, k = V(at), V(normal).normalized(); u = k.orthogonal().normalized(); w = k.cross(u); rnd = random.Random(seed)
    for i in range(count):
        a = TAU * (i + rnd.random() * .5) / max(1, count - 1); lean = 0. if i == 0 else rnd.uniform(.45, .75); q = r * (1 if i == 0 else rnd.uniform(.5, .75)); d = (k + (u * math.cos(a) + w * math.sin(a)) * lean).normalized(); f = p + (d - k * d.dot(k)) * r * .9
        gem(m, f - d * r * .5, f + d * q * length, q, 5, .8, .30, .70, .8, seed=seed + i, part=part, mirror=mirror)


def copy(m, first, last, angle=0., single=False, scale=(1, 1, 1), at=(0, 0, 0), part=None):
    """A copy of the solids first..last: scaled, turned about z, moved. It shares the texture. single: without the mirrored twin (for copies that end up on the middle line)."""
    turn = Matrix.Translation(V(at)) @ Matrix.Rotation(math.radians(angle), 4, 'Z') @ Matrix.Diagonal(V(scale).to_4d())
    for i in range(first, last):
        s = m.solids[i]; me = s['mesh'].copy(); me.transform(turn); m.solids.append({**s, 'mesh': me, 'half': s['half'] and not single, 'part': s['part'] if part is None else part, 'twin': i if s['twin'] is None else s['twin']})


def collar(m, path, s, r, long=.05, material='bone', part=0, mirror=False, sides=8, **k):
    """A raised ring around a limb, where one material ends and the next begins."""
    d = (spline(path, min(1, s + .01)) - spline(path, max(0, s - .01))).normalized(); p = spline(path, s); limb(m, material, [p - d * long / 2, p, p + d * long / 2], prof((0, r * .86), (.5, r * 1.14), (1, r * .86)), 2, sides, caps=(False, False), part=part, mirror=mirror, **k)


def claw(m, path, width, face, arch=.72, keel=.16, n=(14, 6), steps=(7, .03), bands=((.63, 'shell'), (1, 'bone')), thick=.05, lip=.04, rim='mauve', belly='flesh', light=True, layers=6, part=0, mirror=False):
    """A tall closed claw: laminated back, soft belly with a glowing line. Returns the skin of the back."""
    skin = petal(path, width, face, arch, keel); w = lambda u: max(val(width, u), .003)
    plate(m, 'shell', skin, n=n, thick=lambda u: thick * (1 - .8 * u ** 3), lip=lambda u, v: lip * (1 - .8 * u ** 3), bare='s0', turns=2, rim=None if rim is None else {'t0': rim, 't1': rim}, steps=steps, bands=list(bands), part=part, mirror=mirror)
    flat = petal(path, width, face, 0, 0); depth = lambda s, t: w(s) * ((val(arch, s) + val(keel, s)) * .93 + .16 * (1 - t * t)); under = Skin(lambda s, t: flat.on(s, t, -depth(s, t)), lambda s, t: -V(val(face, s)))
    plate(m, belly, under, (0, .97), (-.97, .97), (layers, 4), steps=(layers, .02), bare='all', part=part, mirror=mirror)
    if light: ridge(m, 'glow', under, [(.08, 0), (.5, 0), (.90, 0)], lambda g: .05 * (1 - .6 * g), .012, 8, sides=3, part=part, mirror=mirror)
    return skin


def portal(m, at, tilt, R, depth=.45, lip=.10, sides=22, part=0):
    """A round mouth that looks to the front and `tilt` degrees up: bone lip, ribbed throat, light at its end. Returns the matrix of its frame (z = outwards)."""
    turn = Matrix.Translation(V(at)) @ Matrix.Rotation(math.radians(tilt - 90), 4, 'X'); first = m.count(); lathe(m, 'bone', [(R - lip * .9, -lip * .5), (R - lip * .2, -lip), (R + lip * .75, -lip * .5), (R + lip * .9, lip * .2), (R + lip * .1, lip), (R - lip * .8, lip * .5)], sides=sides, smooth=80, caps=(False, False), part=part)
    lathe(m, 'flesh', [(R - lip * .7, lip * .2), (R - lip * 1.1, -depth * .3), (R - lip * 1.6, -depth * .36), (R - lip * 1.4, -depth * .62), (R - lip * 2.0, -depth * .68), (R - lip * 2.1, -depth)], sides=sides, smooth=50, inside=True, part=part); disc(m, 'glow', R - lip * 1.7, (0, 0, -depth * .97), sides, part, .02); place(m, first, turn); return turn


def scallop(m, base, lean, half, r0, R, folds, material, inner='shell', phase=0., curl=.12, thick=.035, lip=.022, columns=14, part=0):
    """A folded fan like a scallop shell that stands on `base`, leaning back by `lean` degrees. Returns the direction of the ray q = -1..1."""
    sl, cl = math.sin(math.radians(lean)), math.cos(math.radians(lean)); base = V(base)
    def way(q): a = math.radians(half * q); return V((math.sin(a), -sl * math.cos(a) - curl * abs(q) * (1 if lean > 0 else -1), cl * math.cos(a))).normalized()
    skin = Skin(lambda s, q: base + way(q) * mix(r0, R, s) + V((0, cl, sl)) * .055 * R * math.cos(TAU * folds * q + phase) * min(1, s * 1.4), lambda s, q: (0, cl, sl))
    plate(m, material, skin, (0, lambda v: .93 + .07 * math.cos(TAU * folds * v + phase)), (0, 1.03), (6, columns), thick=thick, inner=inner, rim='bone', lip=lip, turns=2, bare='t0 s0', steps=([.45], .012), part=part, mirror=True); return way


# ---- units
def ch_tank():
    m = Grown('ch_tank', 3)
    b = body((-1.12, .08, .50, .05, .05), (-.92, .24, .52, .17, .12), (-.50, .38, .54, .27, .16), (-.06, .42, .55, .30, .16), (.28, .36, .54, .25, .15), (.50, .22, .51, .15, .10), (.63, .06, .47, .05, .04))
    plate(m, 'flesh', b, (-1.12, .63), (0, 1.35), (10, 5), bare='all', mirror=True)
    skirt = petal([(.58, .08, .52), (.62, -.36, .52), (.48, -1.00, .50)], .24, arch=.3); plate(m, 'flesh', skirt, n=(5, 2), bare='all', mirror=True); limb(m, 'glow', [(.74, .02, .50), (.79, -.36, .50), (.70, -.76, .49), (.50, -1.06, .48)], .042, 8, 6, mirror=True)
    # ribs like a trilobite's, each over the next, long bone tips that stand off the sides
    for i, w in enumerate((.97, 1., .95, .84, .68)):
        y = -.08 - .20 * i; r = petal([(.10, y + .05, .875 - .015 * i), (.44 * w, y + .03, .82 - .015 * i), (.74 * w, y - .08, .64), (.96 * w, y - .33 + .005 * i, .37)], prof((0, .12), (.5, .150), (.8, .085), (1, .006)), (.30, .34, 1), .35, .14)
        plate(m, 'shell', r, n=(9, 5), thick=.03, lip=lambda u, v: .017, steps=([.34, .62], .016), bands=[(.62, 'shell'), (1, 'bone')], bare='s0 t0', mirror=True)
    # head shield, a crescent in growth layers whose points run far back along the sides
    c = petal([(0, .32, .84), (.32, .28, .80), (.60, .08, .69), (.81, -.22, .54), (.96, -.62, .38)], (prof((0, .31), (.35, .28), (.7, .16), (1, .005)), prof((0, .26), (.4, .21), (.7, .12), (1, .005))), lambda s: (.7 * s, .55 - .3 * s, 1), .30)
    plate(m, 'shell', c.cross(), (1, 0), (-1, 1), (8, 13), thick=.04, rim={'s1': 'bone'}, lip=lambda u, v: .034 - .014 * v, bare='t0', steps=([.45, .78], .016), mirror=True)
    for s, r in ((.30, .060), (.44, .050), (.58, .040)): pore(m, c, s, -.02, r, 'flesh', 'crystal_l', 1.9, 10, mirror=True, off=.014)
    for s, l in ((.20, .20), (.36, .19), (.52, .16)): p = c.at(s, -.96); horn(m, [p + V((0, -.05, .01)), p + V((l * .5 * s, l * .55, .0)), p + V((l * s, l, -.05))], .044, n=4, sides=6, mirror=True)
    # tail
    p = petal([(0, -.84, .74), (0, -1.06, .64), (0, -1.25, .44)], prof((0, .20), (.5, .15), (1, .008)), arch=.4, keel=.1); plate(m, 'shell', p, t=(0, -1), n=(6, 4), lip=.018, steps=([.6], .014), bands=[(.6, 'shell'), (1, 'bone')], bare='s0 t0', mirror=True)
    # turret: two long shells around a crystal crest
    y0 = -.30; t = m.part('turret', 'turret', (0, y0, .84)); lathe(m, 'flesh', [(.36, 0), (.40, .03), (.36, .08), (.30, .12)], (0, y0, .82), sides=18, part=t, smooth=60)
    h = body((y0 - .72, .04, 1.03, .04, .05), (y0 - .48, .20, 1.00, .15, .12), (y0 - .10, .37, .97, .22, .13), (y0 + .22, .33, .97, .19, .12), (y0 + .46, .20, .98, .12, .10))
    plate(m, 'flesh', h, (y0 - .70, y0 + .46), (0, 1.5), (8, 5), bare='all', part=t, mirror=True)
    plate(m, 'shell', h, (lambda v: y0 + .42 - .20 * v * v, lambda v: y0 - .84 + .44 * v ** 1.4), (.22, 1.30), (10, 6), .03, .035, rim={'t0': 'bone', 't1': 'mauve'}, lip=.022, steps=(4, .016), part=t, mirror=True)
    plate(m, 'team', h, (lambda v: y0 + .30, lambda v: y0 - .62), (lambda u: .36 + .22 * (2 * u - 1) ** 2, lambda u: 1.02 - .34 * (2 * u - 1) ** 2), (8, 4), .066, .035, lip=.018, turns=2, part=t, mirror=True)
    for q, r, l in ((-.42, .052, .15), (-.23, .070, .20), (-.01, .088, .24)): gem(m, (0, y0 + q, 1.09), (0, y0 + q - .08, 1.14 + l), r, 5, part=t, seed=int(q * 100))
    horn(m, [(.17, y0 - .40, 1.10), (.32, y0 - .62, 1.18), (.34, y0 - .84, 1.40)], .064, n=8, sides=7, part=t, mirror=True); horn(m, [(.31, y0 - .28, 1.04), (.46, y0 - .46, 1.08), (.50, y0 - .66, 1.20)], .044, n=5, sides=6, part=t, mirror=True)
    # cannon: two huge prongs that reach far over the front, the crystal between them
    g = m.part('gun', 'gun', (0, .02, 1.0), t, (1, 0, 0), .16); lathe(m, 'flesh', [(.08, -.16), (.21, -.12), (.25, 0), (.20, .12), (.13, .17)], (0, .08, 1.0), axis='y', sides=14, part=g, smooth=60)
    jaw = [(.15, -.02, 1.0), (.37, .20, 1.03), (.41, .58, 1.04), (.32, .96, 1.02), (.09, 1.26, .97)]; k = dict(flat=.70, wide=(1, .3, 0), part=g, mirror=True)
    limb(m, 'bone', jaw, prof((0, .10), (.35, .122), (.7, .082), (1, .010)), 13, 8, **k)
    for q0, q1, r, tone in ((.02, .20, .134, 'shell'), (.18, .42, .146, 'team')): limb(m, tone, [spline(jaw, mix(q0, q1, q)) for q in (0, .33, .66, 1)], prof((0, r * .88), (.6, r * 1.04), (1, r * .98)), 4, 9, **k); collar(m, jaw, q1, r * .96, .055, 'mauve', **k)
    for a, l in ((.56, .17), (.70, .14), (.82, .10)): p = spline(jaw, a); horn(m, [p + V((-.03, -.02, 0)), p + V((-l * .7, l * .35, 0)), p + V((-l, l, 0))], .044, n=3, sides=5, part=g, mirror=True)
    gem(m, (0, .10, 1.01), (0, 1.10, 1.01), .150, 7, .55, .22, .62, .72, part=g); m.mark('muzzle', (0, 1.18, 1.0), g)
    for a, l in ((35, .42), (145, .36), (90, .50)): o = V((math.cos(math.radians(a)) * .12, 0, math.sin(math.radians(a)) * .12)); gem(m, V((0, .14, 1.01)) + o, V((0, .14 + l, 1.01)) + o * 1.7, .056, 5, .6, .35, .7, .7, part=g, seed=a)
    m.mark('exhaust', (0, -1.15, .5), aim=(0, -1, .2)); m.mark('smoke', (.2, -.6, .9)); m.mark('smoke', (-.3, .1, .8)); return m


# ---- buildings
def ch_hq():
    m = Grown('ch_hq', 5, 1.7)
    # ground: terraces like an oyster shell, held by talons
    mound(m, lambda a: (2.485 + .26 * abs(math.sin(math.radians(4 * a))) ** .7) * (1 + .10 * math.sin(math.radians(2 * a)) ** 2), inner=.6, high=.18, steps=(4, .035), n=44, lip=.045)
    # wall behind the armour, bowl with ribs around the light
    ring = lambda material, rows, n=28: raw(m, material, [polar(r, 360 * i / n, z) for r, z in rows for i in range(n)], [[a * n + i, a * n + (i + 1) % n, (a + 1) * n + (i + 1) % n, (a + 1) * n + i] for a in range(len(rows) - 1) for i in range(n)])
    ring('vein', [(1.98, .1), (1.92, .60), (1.70, 1.10)]); ring('bone', [(1.68, 1.08), (1.70, 1.16), (1.61, 1.22), (1.51, 1.18), (1.50, 1.08)]); ring('flesh', [(1.54, 1.12), (1.22, .86), (.74, .74)])
    disc(m, 'glow', .86, (0, 0, .765), 24, lift=.05); first = m.count(); horn(m, [polar(1.54, 11.25, 1.13), polar(1.20, 11.25, .95), polar(.62, 11.25, .82)], .085, .02, .5, 'mauve', n=4, sides=5, mirror=True); last = m.count()
    for a in range(1, 8): copy(m, first, last, 22.5 * a if a < 4 else 22.5 * a - 180)
    # claws that close around the crystal
    first = m.count(); k = claw(m, [(2.14, 0, .05), (2.42, 0, .80), (2.44, 0, 1.65), (2.12, 0, 2.55), (1.54, 0, 3.20), (.98, 0, 3.50)], prof((0, .44), (.3, .45), (.6, .33), (.85, .16), (1, .01)), (1, 0, .8), steps=(8, .035), n=(16, 6), bands=((.50, 'shell'), (.76, 'team'), (1, 'bone')), mirror=True)
    thorns(m, k, [(.12, 0), (.24, 0), (.37, 0)], prof((0, .36), (1, .24)), .075, (0, 0, .9), mirror=True); horn(m, [(2.20, 0, .42), (2.55, 0, .38), (2.80, 0, .0)], .17, .02, .6, n=5, sides=8, mirror=True)
    last = m.count(); copy(m, first, last, 45, scale=(1, 1, .80)); copy(m, first, last, -45, scale=(1, 1, 1.08)); copy(m, first, last, -90, True, (1, 1, 1.16))
    # armour between the claws
    first = m.count(); l = petal([polar(2.10, 22.5, .06), polar(2.26, 22.5, .62), polar(2.06, 22.5, 1.20), polar(1.84, 22.5, 1.62)], prof((0, .56), (.45, .58), (.75, .42), (1, .02)), polar(1, 22.5, .4), .30, .12)
    plate(m, 'shell', l, n=(8, 5), thick=.06, inner='flesh', rim='bone', lip=.038, bare='s0', turns=2, steps=(4, .03), mirror=True)
    plate(m, 'team', l, (.18, lambda v: .86 - .34 * abs(2 * v - 1) ** 1.6), (-.60, .60), (6, 6), .075, .04, rim='mauve', lip=.026, turns=2, mirror=True); last = m.count()
    for a in (-45, -90): copy(m, first, last, a)
    for a in (22.5, -22.5, -67.5): p = polar(2.46, a, .14); cluster(m, p, (p.x * .25, p.y * .25, 1), .115, 4, int(a), 3.6, mirror=True)
    # gate: a mouth that leans back between two horns
    w = prof((0, .50), (.4, .62), (.8, .44), (1, .10)); o = petal([(0, 2.46, .08), (0, 2.18, .75), (0, 1.80, 1.45)], w, (0, 1, .5), .14)
    plate(m, 'glow', o, n=(6, 4), off=-.12, bare='all', mirror=False); edge = [o.on(q, -1.04, -.02) for q in (0, .25, .5, .75, .93, 1)] + [o.on(1, 0, -.02)]; limb(m, 'flesh', edge, .11, 12, 7, caps=(False, False), mirror=True)
    hood = petal([(0, 1.86, 1.50), (0, 1.62, 1.52), (0, 1.36, 1.10)], prof((0, .30), (.5, .72), (1, .80)), (0, .1, 1), .35, .1); plate(m, 'shell', hood, t=(0, 1), n=(6, 4), thick=.06, rim='bone', lip=.035, bare='t0 s1', steps=(3, .025), mirror=True)
    d = m.part('gate', 'lid', (.60, 2.18, .7), axis=(0, -.45, .89), value=-80); plate(m, 'shell', o, (.02, .97), (-.03, -.96), (9, 4), thick=.05, inner='flesh', rim='bone', lip=.028, turns=2, steps=(4, .02), part=d, mirror=True)
    horn(m, [(.70, 2.60, .02), (1.06, 2.44, .75), (.90, 2.12, 1.60), (.16, 1.96, 2.28)], .21, .02, .6, n=13, sides=9, flat=.75, wide=(0, 1, .4), mirror=True)
    horn(m, [(1.02, 2.46, .06), (1.34, 2.40, .55), (1.38, 2.36, 1.15), (1.20, 2.40, 1.62)], .13, .02, .8, n=7, sides=7, mirror=True); gem(m, (0, 1.86, 1.52), (0, 1.98, 2.20), .17, 6)
    # crystal
    c = m.part('crystal', 'float', (0, 0, 2.3), axis=(0, 0, 1), value=.10); gem(m, (0, 0, 1.15), (0, 0, 3.75), .56, 7, .30, .36, .68, .80, part=c)
    for a, r, z, l in ((30, .20, 1.55, 1.30), (150, .24, 1.45, 1.55), (265, .18, 1.70, 1.15)): p = polar(.34, a, z); gem(m, p, p + polar(.42, a, l), r, 5, .4, .35, .7, .8, part=c, seed=a)
    o = m.part('shards', 'spin', (0, 0, 2.0), axis=(0, 0, 1), value=.06)
    for a in (90, 210, 330): p = polar(1.02, a, 1.75); gem(m, p, p + V((0, 0, .62)), .10, 5, part=o, seed=a)
    m.mark('exit', (0, 3.3, 0)); m.mark('smoke', (1.4, .6, 1.8)); m.mark('smoke', (-1.5, -.6, 2.2)); m.mark('smoke', (0, -1.7, 2.6)); m.mark('lamp', (0, 2.7, 1.0)); return m


def nugget(m, at, r, seed, material='ore', part=0, mirror=False):
    """A lump with flat faces."""
    rnd = random.Random(seed); g = (1 + 5 ** .5) / 2; turn = Matrix.Rotation(rnd.uniform(0, 6), 3, 'Z') @ Matrix.Rotation(rnd.uniform(0, 6), 3, 'X'); wide = V((rnd.uniform(.85, 1.2), rnd.uniform(.8, 1.1), rnd.uniform(.7, .95)))
    points = [V(q).normalized() * rnd.uniform(.82, 1.12) for a in (-1, 1) for b in (-g, g) for q in ((0, a, b), (a, b, 0), (b, 0, a))]; m.hull(material, [V(at) + turn @ V((q.x * wide.x, q.y * wide.y, q.z * wide.z)) * r for q in points], part=part, mirror=mirror, sym=False, smooth=12)


def heap(m, at, across, high, count, size, seed=1, part=0):
    """A heap of ore: a lumpy hill with nuggets on it."""
    rnd = random.Random(seed); at = V(at); hill = lambda q: high * (1 - q * q); rows = [(.02, 1.), (.35, 1.), (.65, 1.), (.90, -.6)]; n = 12
    raw(m, 'ore', [at + polar(across * q * rnd.uniform(.9, 1.1), 360 * k / n, hill(q) * rnd.uniform(.8, 1.) * h - .03) for q, h in rows for k in range(n)], [[(i + 1) * n + k, (i + 1) * n + (k + 1) % n, i * n + (k + 1) % n, i * n + k] for i in range(3) for k in range(n)], part, False, 20)
    for i in range(count): a, q = i * 137.5, 1.02 * math.sqrt((i + .3) / count); r = size * rnd.uniform(.75, 1.15) * (1.1 - .35 * q); nugget(m, at + polar(across * q, a, hill(q) + r * .25), r, seed + i, part=part)


def orb(m, at, r, part=0):
    """A ball of dark crystal with light in its cracks."""
    blob(m, 'orb', at, r, r, n=(18, 10), part=part)


def place(m, first, matrix):
    """Moves the solids made since `first`."""
    for s in m.solids[first:]: s['mesh'].transform(matrix)


def ch_worker():
    m = Grown('ch_worker', 7); y0 = -.10
    # smooth dome like a horseshoe crab's, open at the back
    wide = prof((-90, .30), (-66, .55), (-50, 1.04), (-34, .99), (0, .93), (45, .93), (90, .92)); high = prof((0, .99), (.35, .95), (.60, .78), (.82, .55), (1, .44)); d = round_(wide, high, (0, y0, 0))
    plate(m, 'shell', d, (.44, 1), (1, -.60), (9, 14), thick=.04, rim={'s1': 'bone', 's0': 'mauve', 't1': 'bone'}, lip=lambda u, v: .020 + .012 * u, bare='t0', steps=([.40, .74], .018), mirror=True)
    plate(m, 'team', d, (lambda v: .47 + .06 * v, lambda v: .875 - .10 * v ** 2), (.985, .05), (6, 10), .034, .035, rim='mauve', lip=.020, bare='t0', turns=2, mirror=True); ridge(m, 'bone', d, [(.47, 1), (.70, 1), (.93, 1)], .036, .03, 6)
    ridge(m, 'bone', d, [(.52, .62), (.70, .52), (.90, .50)], .032, .06, 7, mirror=True); pore(m, d, .68, .30, .058, 'flesh', 'crystal_l', 1.7, 10, mirror=True, off=.05)
    for t in (.12, -.02, -.16, -.30): pore(m, d, .90, t, .026, 'flesh', 'glow', 1.3, 6, mirror=True, off=.012)
    b = body((-1.00, .10, .56, .06, .05), (-.70, .40, .55, .16, .15), (-.10, .62, .52, .20, .20), (.50, .50, .50, .16, .16), (.76, .14, .46, .08, .08)); plate(m, 'flesh', b, (-1.0, .76), (.5, 1.7), (7, 4), bare='all', mirror=True)
    limb(m, 'glow', [(.10, .66, .38), (.62, .34, .38), (.74, -.16, .38), (.58, -.66, .40)], .040, 9, 6, mirror=True)
    # sac: fleshy lips, a cradle of ribs and the load that rises in it
    c = V((0, -.32, 0)); n = 20; ring = lambda material, rows: raw(m, material, [c + polar(r, 360 * i / n, z) for r, z in rows for i in range(n)], [[a * n + i, a * n + (i + 1) % n, (a + 1) * n + (i + 1) % n, (a + 1) * n + i] for a in range(len(rows) - 1) for i in range(n)])
    ring('flesh', [(.62, .60), (.59, .84), (.52, .93), (.46, .92), (.42, .83)]); ring('vein', [(.42, .83), (.37, .76), (.20, .735), (.01, .73)])
    for a in (-68, -30, 6, 44): horn(m, [c + polar(.60, a, .66), c + polar(.66, a, .98), c + polar(.52, a + 4, 1.20), c + polar(.34, a + 10, 1.27)], .062, .012, .7, n=8, sides=6, mirror=True)
    l = m.part('load', 'door', c + V((0, 0, .5)), axis=(0, 0, 1), value=.34)
    heap(m, c + V((0, 0, .46)), .37, .14, 13, .105, 3, l)
    # abdomen with side spines and the long tail
    for i in range(3): y = -.78 - .10 * i; horn(m, [(.24 - .05 * i, y + .06, .66 - .03 * i), (.44 - .07 * i, y, .64 - .03 * i), (.56 - .10 * i, y - .14, .54)], .055, n=4, sides=6, mirror=True)
    a = petal([(0, -.72, .82), (0, -.92, .76), (0, -1.06, .62)], prof((0, .30), (.6, .22), (1, .06)), arch=.4, keel=.15); plate(m, 'shell', a, t=(0, -1), n=(6, 4), lip=.02, bare='s0 t0', rim='mauve', steps=(3, .016), mirror=True); horn(m, [(0, -.92, .68), (0, -1.06, .72), (0, -1.17, .87)], .060, n=5, sides=7)
    # mandibles, broad scoops with teeth
    j = m.part('jaw', 'sway', (.30, .70, .46), axis=(0, 0, 1), value=13); p = petal([(.28, .66, .47), (.52, .88, .45), (.46, 1.10, .40), (.12, 1.21, .34)], prof((0, .09), (.4, .12), (.75, .08), (1, .008)), (0, 0, 1), .35)
    plate(m, 'mauve', p, n=(9, 4), thick=.04, lip=.024, rim='bone', turns=2, steps=([.45], .014), bands=[(.45, 'mauve'), (1, 'bone')], part=j, mirror=True); lathe(m, 'flesh', [(.0, -.06), (.09, -.04), (.10, .03), (.0, .07)], (.30, .70, .46), sides=8, part=j, mirror=True, smooth=70)
    for s in (.42, .60, .78): q = p.at(s, 1 if (p.at(s, 1) - V((0, .8, .4))).length < (p.at(s, -1) - V((0, .8, .4))).length else -1); gem(m, q + V((.02, 0, -.01)), q + V((-.10, -.05, 0)), .034, 5, part=j, mirror=True)
    m.mark('exhaust', (0, -1.0, .5), aim=(0, -1, .2)); m.mark('smoke', (.3, .3, .8)); m.mark('smoke', (-.4, -.5, .8)); return m


def ch_mirage():
    m = Grown('ch_mirage', 8)
    b = body((-.88, .05, .47, .05, .05), (-.66, .17, .48, .14, .11), (-.22, .24, .49, .19, .14), (.28, .18, .47, .15, .11), (.76, .085, .43, .08, .06), (1.09, .014, .39, .013, .013)); plate(m, 'flesh', b, (-.88, 1.0), (0, 1.8), (11, 6), bare='all', mirror=True)
    # beak: two long shells around a seam of light, then back plates in layers
    slot = lambda u: .06 + .24 * math.sin(math.pi * min(1., .18 + .82 * u)) ** .8; plate(m, 'shell', b, (lambda v: .20 - .16 * v * v, 1.10), (slot, 1.25), (11, 5), lambda u, v: .034 * (1 - u) + .006, .025, rim={'t0': 'bone', 't1': 'mauve', 's0': 'bone'}, lip=lambda u, v: .016 - .008 * u, bare='s1', turns=2, steps=([.30, .60], .010), mirror=True)
    plate(m, 'glow', b, (.22, 1.0), (0, lambda u: slot(u) + .08), (10, 2), .005, bare='all', mirror=True)
    for i, (y, l) in enumerate(((.30, .40), (-.02, .42), (-.36, .42))): plate(m, ('mauve', 'shell', 'shell')[i], b, (lambda v, y=y: y - .10 * v * v, lambda v, y=y, l=l: y - l + .05 * v * v), (0, 1.12), (4, 6), lambda u, v: .012 + .034 * u, .025, rim='bone', lip=.015, turns=2, bare='t0', mirror=True)
    pore(m, b, .50, .72, .034, 'flesh', 'crystal_l', 2.2, 8, mirror=True, off=.026); limb(m, 'glow', [(.10, .42, .40), (.20, .0, .385), (.21, -.34, .385), (.11, -.72, .41)], .030, 8, 5, mirror=True)
    # wings: a bone leading edge, two shells with light between them, thorns behind
    w = m.part('wing', 'sway', (.14, -.10, .50), axis=(0, 1, 0), value=7); f = petal([(.12, .08, .53), (.36, -.16, .58), (.56, -.50, .54), (.63, -.90, .43)], (prof((0, .10), (.5, .06), (1, .004)), prof((0, .46), (.35, .34), (.7, .15), (1, .004))), (.12, 0, 1), (lambda s: .16)); plate(m, 'vein', f, (0, .92), n=(8, 5), thick=.03, bare='all', part=w, mirror=True)
    for a, e in ((-1., .16), (.36, 1.)): plate(m, 'shell', f, (0, 1), (a, e), (10, 3), .020, .022, lip=.012, rim='mauve', turns=2, bare='s0', steps=([.24, .66], .012), bands=[(.24, 'shell'), (.66, 'team'), (1, 'mauve')], part=w, mirror=True)
    ridge(m, 'glow', f, [(.06, .26), (.45, .26), (.88, .26)], .030, .012, 8, sides=3, part=w, mirror=True); horn(m, [f.on(s, -.9, .01) for s in (0, .2, .4, .6, .8, 1)] + [V((.650, -1.04, .40))], .040, .006, .6, n=11, sides=6, part=w, mirror=True)
    for s, l in ((.24, .15), (.40, .15), (.56, .13), (.72, .10)): p = f.at(s, .95); horn(m, [p + V((0, .03, 0)), p + V((.02, -l * .5, .0)), p + V((.05, -l, -.02))], .024, n=3, sides=5, part=w, mirror=True)
    # small fins beside the beak
    c = m.part('fin', 'sway', (.10, .56, .45), axis=(0, 1, 0), value=-9); q = petal([(.08, .60, .46), (.22, .50, .51), (.33, .30, .53)], prof((0, .085), (.45, .070), (1, .004)), (0, 0, 1), .2); plate(m, 'mauve', q, n=(6, 3), thick=.020, inner='flesh', lip=.011, turns=2, bare='s0', steps=([.52], .008), bands=[(.52, 'mauve'), (1, 'bone')], part=c, mirror=True)
    # tail: glowing throats under two raised fins
    lathe(m, 'bone', [(.055, 0), (.074, .02), (.060, .05)], (.095, -.76, .51), rot=(68, 0, 0), sides=9, mirror=True, smooth=70); gem(m, (.095, -.74, .51), (.095, -.94, .57), .052, 5, mirror=True); lathe(m, 'bone', [(.045, 0), (.062, .02), (.050, .05)], (0, -.84, .47), rot=(80, 0, 0), sides=9, smooth=70); gem(m, (0, -.82, .47), (0, -1.0, .49), .046, 5)
    q = petal([(.10, -.48, .57), (.20, -.74, .64), (.33, -1.02, .68)], prof((0, .10), (.5, .095), (1, .005)), (.25, .05, 1), .25); plate(m, 'shell', q, n=(7, 3), thick=.022, inner='mauve', rim='mauve', lip=.014, turns=2, bare='s0', steps=([.34, .62], .010), bands=[(.34, 'shell'), (.62, 'mauve'), (1, 'bone')], mirror=True)
    # turret: a drop-shaped hood and the needle between two claws
    y0 = -.16; t = m.part('turret', 'turret', (0, y0, .66)); lathe(m, 'flesh', [(.15, 0), (.17, .03), (.13, .07)], (0, y0, .64), sides=12, part=t, smooth=60)
    h = body((y0 - .34, .02, .765, .02, .02), (y0 - .18, .11, .76, .08, .06), (y0 + .02, .155, .75, .10, .06), (y0 + .18, .08, .76, .05, .05)); plate(m, 'shell', h, (lambda v: y0 + .18 - .03 * v, y0 - .34), (0, 1.2), (8, 5), .01, .02, rim='bone', lip=.015, turns=2, bare='t0', steps=([.36, .68], .014), part=t, mirror=True)
    for y, l in ((-.10, .09), (-.20, .11)): horn(m, [(0, y0 + y, .84), (0, y0 + y - .05, .87), (0, y0 + y - l, .845 + l * .5)], .026, n=3, sides=5, part=t)
    for r, l in ((.115, .46), (.070, .32)): horn(m, [(r * .6, y0 + .08, .76), (r * 1.25, y0 + .10 + l * .5, .77), (r * .50, y0 + .10 + l, .765)], .027, .005, .7, n=7, sides=6, part=t, mirror=True)
    gem(m, (0, y0 + .10, .765), (0, .98, .765), .062, 6, .7, .16, .60, .62, part=t); m.mark('muzzle', (0, 1.0, .765), t)
    m.mark('exhaust', (0, -.92, .5), aim=(0, -1, .1)); m.mark('smoke', (0, -.4, .7)); return m


def ch_drone():
    m = Grown('ch_drone', 9)
    # thorax and head
    b = body((-.20, .06, .38, .05, .05), (-.08, .16, .38, .13, .12), (.08, .19, .38, .15, .13), (.22, .12, .37, .10, .10), (.28, .05, .36, .05, .05)); plate(m, 'flesh', b, (-.2, .28), (0, 1.8), (6, 6), bare='all', mirror=True)
    plate(m, 'shell', b, (lambda v: .25 - .10 * v, lambda v: -.22 + .10 * v), (.06, 1.15), (6, 5), .014, .025, rim='bone', lip=.014, turns=2, steps=([.55], .012), mirror=True); plate(m, 'team', b, (.17, -.13), (lambda u: .24 + .20 * (2 * u - 1) ** 2, lambda u: 1.02 - .22 * (2 * u - 1) ** 2), (4, 4), .040, .02, rim='mauve', lip=.010, turns=1, mirror=True); plate(m, 'glow', b, (.22, -.18), (0, .10), (4, 1), .012, bare='all', mirror=True)
    h = body((.24, .05, .37, .04, .04), (.34, .13, .37, .09, .08), (.45, .09, .35, .07, .06), (.52, .02, .33, .02, .02)); plate(m, 'shell', h, (.24, .52), (0, 1.5), (5, 6), lip=.012, turns=2, bare='s0 s1 t0', mirror=True)
    gem(m, (.075, .32, .42), (.115, .47, .385), .062, 6, .6, .45, .75, .7, mirror=True); horn(m, [(.04, .42, .42), (.11, .51, .50), (.19, .54, .60)], .017, .004, n=5, sides=5, mirror=True)
    # abdomen in rings with spikes, curled under the body with the stinger in front
    path = [(0, -.12, .40), (0, -.33, .43), (0, -.50, .31), (0, -.40, .13), (0, -.12, .085)]; r = prof((0, .055), (.25, .125), (.55, .105), (1, .04)); limb(m, 'flesh', path, lambda s: r(s) * .9, 14, 8, wide=(1, 0, 0))
    for i in range(6):
        a, e = i / 6 + .01, (i + 1) / 6 + .012; k = r((a + e) / 2); limb(m, ('mauve', 'shell', 'team', 'shell', 'shell', 'bone')[i], [spline(path, mix(a, e, q)) for q in (0, .5, 1)], prof((0, k * .90), (.6, k * 1.10), (1, k * 1.18)), 3, 10, wide=(1, 0, 0), caps=(False, False))
        if i < 4: p = spline(path, e - .02); d = spline(path, e) - spline(path, a); u = V((0, -d.z, d.y)).normalized() * (1 if d.y < 0 else 1); u = u if (p + u - V((0, -.30, .25))).length > (p - u - V((0, -.30, .25))).length else -u; horn(m, [p + u * k * .9, p + u * (k + .05) + d * .12, p + u * (k + .08) + d * .40], .030, .004, n=3, sides=5); horn(m, [p + V((k * .95, 0, 0)), p + V((k * 1.2 + .03, 0, 0)) + d * .15, p + V((k * 1.2 + .05, 0, 0)) + d * .42], .026, .004, n=3, sides=5, mirror=True)
    lathe(m, 'bone', [(.040, -.03), (.060, 0), (.045, .05)], (0, -.10, .085), axis='y', sides=9, smooth=70); g = m.part('sting', 'gun', (0, -.1, .085), 0, (1, 0, 0), .08); gem(m, (0, -.10, .085), (0, .55, .10), .050, 6, .7, .2, .62, .66, part=g); m.mark('muzzle', (0, .57, .10), g)
    # wings: glowing blades with a bone edge
    for name, y, yaw, l, v in (('wing', .04, 8, .455, 20), ('hindwing', -.08, -26, .35, -16)):
        w = m.part(name, 'sway', (.10, y, .48), axis=(0, 1, 0), value=v); q = lambda s, o=0.: V((.10, y, .49)) + polar(s * l, yaw - 14 * s, .09 * s + o)
        f = petal([q(0), q(.4, .02), q(.75, .02), q(1)], (prof((0, .02), (.4, .035), (1, .004)), prof((0, .03), (.55, .105 * l / .5), (.85, .07 * l / .5), (1, .004))), (0, 0, 1), .1); plate(m, 'crystal_l', f, n=(7, 3), thick=.012, inner='crystal', lip=.007, turns=1, bare='s0', rim='glow', part=w, mirror=True)
        horn(m, [f.at(s, -1) for s in (0, .33, .66, 1)], .020, .005, .6, n=7, sides=5, part=w, mirror=True)
    for y in (.10, -.06): horn(m, [(.10, y, .28), (.24, y + .02, .22), (.22, y + .05, .06)], .016, .004, .5, n=5, sides=5, mirror=True)
    m.mark('smoke', (0, -.1, .5)); return m


def ch_shield():
    m = Grown('ch_shield', 10)
    # body: a limpet of overlapping shells with bone tips
    lathe(m, 'flesh', [(.10, .28), (.42, .34), (.60, .46), (.40, .62), (.24, .66)], sides=20, smooth=70); first = m.count()
    f = petal([(.16, 0, .74), (.42, 0, .70), (.66, 0, .56), (.84, 0, .34)], prof((0, .10), (.45, .245), (.75, .17), (1, .006)), (.3, .12, 1), .32, .1); plate(m, 'shell', f, n=(9, 6), thick=.035, lip=.018, rim=None, steps=([.36, .70], .016), bands=[(.70, 'shell'), (1, 'bone')], bare='s0'); last = m.count()
    for a in range(60, 360, 60): copy(m, first, last, a)
    first = m.count(); f = petal([(.14, 0, .80), (.34, 0, .78), (.54, 0, .66)], prof((0, .08), (.5, .19), (1, .01)), (.3, .1, 1), .3, .1); plate(m, 'team', f, n=(6, 5), thick=.035, lip=.018, rim='bone', turns=2, bare='s0'); place(m, first, Matrix.Rotation(math.radians(30), 4, 'Z')); last = m.count()
    for a in range(60, 360, 60): copy(m, first, last, a)
    n = 12
    for a in range(0, 360, 60): limb(m, 'glow', [polar(.60, a + 14, .42), polar(.66, a + 30, .42), polar(.60, a + 46, .42)], .035, 3, 5, caps=(False, False))
    # cradle around the orb
    lathe(m, 'bone', [(.20, .80), (.24, .84), (.20, .89), (.13, .88)], sides=16, smooth=80); disc(m, 'glow', .14, (0, 0, .875), 14); first = m.count(); horn(m, [polar(.20, 45, .82), polar(.44, 45, .92), polar(.50, 45, 1.16), polar(.40, 45, 1.40)], .050, .008, .7, n=9, sides=7, flat=.7, mirror=True); last = m.count(); copy(m, first, last, -90)
    o = m.part('orb', 'float', (0, 0, 1.22), axis=(0, 0, 1), value=.035); orb(m, (0, 0, 1.22), .27, o)
    # the great ring: shell arcs held by bone clasps, tilted
    turn = Matrix.Translation((0, 0, 1.16)) @ Matrix.Rotation(math.radians(-17), 4, 'X'); r = m.part('ring', 'spin', (0, 0, 1.16), axis=tuple(turn.to_3x3() @ UP), value=.10); first = m.count()
    arc = lambda a0, a1, R=.88, z=0., k=5: [polar(R, mix(a0, a1, i / (k - 1)), z) for i in range(k)]
    limb(m, 'shell', arc(-22, 22), prof((0, .085), (.5, .105), (1, .085)), 7, 8, .55, UP, part=r, caps=(False, False)); limb(m, 'team', arc(-17, 17, .915), prof((0, .03), (.5, .105), (1, .03)), 6, 7, .62, UP, part=r); limb(m, 'glow', arc(-20, 20, .80), .028, 6, 5, part=r, caps=(False, False))
    limb(m, 'bone', arc(20, 40, .88, 0, 3), prof((0, .088), (.25, .118), (.75, .118), (1, .088)), 6, 8, .72, UP, part=r, caps=(False, False)); gem(m, polar(.93, 30), polar(1.02, 30, .0) + V((0, 0, .0)), .06, 5, 1., .3, .7, .7, part=r); horn(m, [polar(.92, 24, .05), polar(.97, 27, .14), polar(.94, 34, .25)], .042, n=5, sides=6, part=r); last = m.count()
    for a in range(60, 360, 60): copy(m, first, last, a)
    place(m, first, turn); m.mark('muzzle', (0, 0, 1.22), o, (0, 0, 1)); m.mark('exhaust', (0, -.6, .4), aim=(0, -1, .1)); m.mark('smoke', (.3, 0, .8)); return m
def leg(m, name, hip, knee, foot, phase, r=.06, parent=0, spike=.22, shell='shell', toe=.16, front=False, joint=.46):
    """A walking leg on both sides: fleshy thigh under a shell that runs out in a thorn, dark upper shin, second joint, bone shank, claws on the ground. All joints turn about x.
    The game lifts a foot by bending the shank back 38 degrees: it has to be short, or the foot swings into the next leg; `joint` is the place of the bend between knee and ankle.
    phase 0 or .5: the game stands still at gait .25 or .75, with all feet down. The foot stands straight below its hip (same y), or it would leave the ground at one end of its stance. shell: material of the upper half of the thigh plate. front: long claw forward."""
    hip, knee, foot = V(hip), V(knee), V(foot); up = lambda q: V((0, 0, q)); ankle = foot + up(r * 1.5); side = V((foot.x - hip.x, foot.y - hip.y, 0)).normalized(); wide = UP.cross(side)
    path = [knee - side * r * .3 + up(r * .3), knee.lerp(ankle, .32) + side * r * 1.5, knee.lerp(ankle, .72) + side * r * .7, ankle]; bend = spline(path, joint)
    a = m.part(name, 'leg', hip, parent, (1, 0, 0), phase); b = m.part(name + ' shank', 'shin', bend, a, (1, 0, 0), phase); c = m.part(name + ' foot', 'foot', ankle, b, (1, 0, 0), phase)
    limb(m, 'flesh', [hip - side * r * .5, hip.lerp(knee, .5) + up(r * .5), knee], prof((0, r * 1.05), (.5, r * 1.1), (1, r * .85)), 6, 7, part=a, mirror=True)
    along = (knee - hip).normalized(); top = (UP - along * along.z).normalized(); f = petal([hip.lerp(knee, .10) + top * r * 1.25, hip.lerp(knee, .55) + top * r * 1.55, knee + top * r * 1.35 + along * r * .4, knee + side * r * 1.6 + up(r * 1.1 + spike)], prof((0, r * 1.1), (.4, r * 1.85), (.75, r * 1.15), (1, .004)), top, .75, .1)
    plate(m, 'shell', f, n=(9, 4), thick=.025, inner='flesh', lip=r * .22, turns=2, rim='mauve', steps=([.28, .78], r * .2), bands=[(.28, 'shell'), (.78, shell), (1, 'bone')], part=a, mirror=True)
    limb(m, 'shell', [spline(path, q * joint) for q in (0, .35, .70, 1.0)], prof((0, r * .85), (.65, r * 1.25), (1, r * 1.12)), 5, 7, .8, wide, part=a, mirror=True, caps=(False, False))
    limb(m, 'bone', [spline(path, mix(joint - .02, 1, q)) for q in (0, .33, .66, 1)], prof((0, r * .80), (.25, r * .98), (1, r * .44)), 6, 7, .75, wide, part=b, mirror=True)
    ball = lambda at, q, part: lathe(m, 'flesh', [(0, -q), (q * .8, -q * .6), (q, 0), (q * .8, q * .6), (0, q)], tuple(at), axis='x', sides=8, part=part, mirror=True, smooth=80); ball(knee, r, a); ball(bend, r * 1.02, b)
    for x, y in ((0, 1), (-.95 if front else .95, -.3), (.1 if front else -.1, -.9)): d = (side * y - wide * x).normalized(); horn(m, [ankle - up(r * .2), ankle + d * toe * .55 + up(r * .35), foot + d * toe * 1.2], r * .55, .006, .7, n=4, sides=6, part=c, mirror=True)
    return a, b, c


def ch_aa():
    m = Grown('ch_aa', 11)
    b = body((-.62, .08, .98, .06, .05), (-.45, .26, .98, .17, .14), (0, .34, .97, .21, .17), (.43, .26, .96, .16, .13), (.62, .08, .94, .05, .05)); plate(m, 'flesh', b, (-.60, .60), (0, 1.9), (8, 7), bare='all', mirror=True)
    plate(m, 'shell', b, (lambda v: .57 - .06 * v, lambda v: -.66 + .10 * v), (0, 1.12), (8, 6), .025, .03, rim='bone', lip=.018, turns=2, bare='t0', steps=([.30, .62], .016), mirror=True)
    for x, y, r in ((.10, .47, .034), (.17, .40, .026)): gem(m, (x, y + .04, 1.02), (x * 1.3, y + .12, 1.05), r, 5, .9, .5, .8, .6, mirror=True)
    horn(m, [(.05, .54, .92), (.13, .68, .88), (.06, .80, .80)], .030, n=5, sides=6, mirror=True)
    leg(m, 'front leg', (.22, .42, .95), (.58, .44, 1.38), (.74, .43, -.05), 0, .074, shell='team', front=True); leg(m, 'hind leg', (.22, -.44, .95), (.65, -.46, 1.38), (.865, -.45, -.05), .5, .074, shell='team')
    # turret: two scallop fans, one leaning back, one forward, so that one always shows its broad side; a crystal spine on every fold
    y0 = -.04; t = m.part('turret', 'turret', (0, y0, 1.16)); lathe(m, 'flesh', [(.20, 0), (.24, .04), (.18, .11), (.13, .20)], (0, y0, 1.12), sides=14, part=t); shots = []
    for base, lean, half, R, folds, phase, material, rays in ((V((0, y0 - .09, 1.24)), 25, 74, .60, 2, 0., 'team', ((0, 1.08), (.5, 1.04), (1, .92))), (V((0, y0 + .10, 1.20)), -30, 60, .44, 1.5, math.pi, 'mauve', ((1 / 3, .96), (1, .84)))):
        way = scallop(m, base, lean, half, .06, R, folds, material, 'shell', phase, columns=12, part=t); off = V((0, -.05 if lean > 0 else .05, 0))
        for q, l in rays:
            d = way(q); k = dict(part=t, mirror=q > 0); limb(m, 'bone', [base + d * .08 + off, base + d * R * .55 + off, base + d * R * .98 + off * .3, base + d * (R + .09)], prof((0, .022), (.7, .036), (.88, .062), (1, .046)), 6, 7, caps=(False, False), **k)
            gem(m, base + d * R * .86, base + d * l, .058, 6, .8, .28, .60, .70, seed=int(q * 9), **k); shots += [(l, base + V((d.x * x, d.y, d.z)) * l, V((d.x * x, d.y, d.z))) for x in ((1, -1) if q else (1,))]
    for _, p, d in sorted(shots, key=lambda a: -a[0]): m.mark('muzzle', p, t, d)
    for x, l in ((.12, .26), (.20, .18)): horn(m, [(x, y0 - .10, 1.18), (x * 1.3, y0 - .28, 1.20), (x * 1.3, y0 - .24 - l, 1.32)], .042, n=5, sides=6, part=t, mirror=True)
    m.mark('exhaust', (0, -.5, 1.0), aim=(0, -1, .1)); m.mark('smoke', (0, 0, 1.2)); return m


def ch_tesla():
    m = Grown('ch_tesla', 12)
    b = body((-1.06, .05, .52, .05, .05), (-.80, .36, .53, .20, .14), (-.25, .58, .52, .31, .20), (.25, .54, .52, .29, .20), (.60, .34, .51, .21, .14), (.86, .16, .48, .10, .08), (.94, .06, .47, .05, .04)); plate(m, 'flesh', b, (-1.06, .94), (0, 1.8), (10, 7), bare='all', mirror=True)
    # wing cases with team inlays, neck shield, head
    plate(m, 'shell', b, (lambda v: .30 - .10 * v * v, lambda v: -1.12 + .44 * v ** 2), (.10, 1.10), (10, 7), lambda u, v: .03 + .015 * u, .035, rim={'t0': 'bone', 't1': 'bone'}, lip=.022, steps=(4, .018), turns=2, mirror=True)
    plate(m, 'team', b, (.20, -.80), (lambda u: .25 + .28 * (2 * u - 1) ** 2, lambda u: 1.04 - .32 * (2 * u - 1) ** 2), (7, 4), .070, .03, rim='mauve', lip=.018, turns=2, mirror=True)
    plate(m, 'shell', b, (lambda v: .70 - .08 * v * v, lambda v: .22 - .20 * v * v), (0, 1.08), (6, 7), lambda u, v: .03 + .045 * u, .035, rim='bone', lip=.024, bare='t0', steps=([.5], .016), turns=2, mirror=True)
    plate(m, 'mauve', b, (.93, .64), (0, 1.0), (4, 5), .02, .03, lip=.016, bare='t0', turns=2, mirror=True); gem(m, (.13, .76, .56), (.20, .92, .55), .052, 6, .7, .5, .8, .6, mirror=True)
    horn(m, [(.08, .86, .46), (.24, .98, .44), (.20, 1.13, .40), (.05, 1.19, .36)], .048, .006, .7, n=7, sides=7, flat=.7, wide=(1, 0, 0), mirror=True)
    for name, y, k, f, p in (('front leg', .50, .54, .52, 0), ('middle leg', -.05, -.06, -.05, .5), ('hind leg', -.70, -.73, -.71, 0)): leg(m, name, (.42, y, .50), (.76, k, .82), (.86, f, -.035), p, .060, spike=.15, toe=.12, front=y > 0, shell='team' if y == -.05 else 'shell')
    # coil: a bone spiral around a floating crystal, between two horns that almost meet
    c = V((0, -.18, 0)); lathe(m, 'flesh', [(.34, .74), (.32, .83), (.25, .90), (.16, .92)], c, sides=16); lathe(m, 'bone', [(.25, .86), (.29, .90), (.26, .95), (.18, .94)], c, sides=18, smooth=80, caps=(False, False)); disc(m, 'glow', .20, c + V((0, 0, .935)), 14)
    limb(m, 'bone', [c + polar(mix(.25, .19, i / 12), i * 60 + 20, .94 + i * .026) for i in range(13)], prof((0, .030), (.8, .024), (1, .006)), 30, 5)
    o = m.part('coil', 'float', c + V((0, 0, 1.17)), axis=(0, 0, 1), value=.03); gem(m, c + V((0, 0, .96)), c + V((0, 0, 1.49)), .165, 7, .45, .42, .70, .8, part=o); m.mark('muzzle', c + V((0, 0, 1.40)), o)
    path = [(.30, .12, .80), (.62, .02, .98), (.67, -.16, 1.22), (.44, -.24, 1.42), (.19, -.20, 1.43)]; k = dict(flat=.72, wide=(0, 1, 0), mirror=True)
    limb(m, 'bone', path, prof((0, .11), (.4, .095), (1, .008)), 13, 8, **k); limb(m, 'shell', [spline(path, q) for q in (0, .15, .32)], prof((0, .13), (1, .118)), 4, 8, **k); collar(m, path, .32, .116, .05, 'mauve', **k)
    for s in (.50, .66): p = spline(path, s); horn(m, [p, p + V((.07, -.02, .06)), p + V((.10, -.05, .16))], .036, n=3, sides=5, mirror=True)
    m.mark('exhaust', (0, -1.05, .5), aim=(0, -1, .2)); m.mark('smoke', (.3, -.4, .8)); m.mark('smoke', (-.2, .4, .8)); return m


def ch_artillery():
    m = Grown('ch_artillery', 13)
    b = body((-.82, .06, 1.38, .05, .05), (-.60, .31, 1.38, .20, .16), (0, .40, 1.36, .25, .21), (.56, .31, 1.35, .20, .17), (.80, .09, 1.32, .06, .06)); plate(m, 'flesh', b, (-.82, .80), (0, 1.9), (8, 7), bare='all', mirror=True)
    plate(m, 'shell', b, (lambda v: .79 - .08 * v, lambda v: -.92 + .14 * v), (0, 1.15), (9, 6), .03, .035, rim='bone', lip=.022, turns=2, bare='t0', steps=([.28, .58], .02), mirror=True)
    for x, y, r in ((.10, .60, .045), (.20, .52, .035)): gem(m, (x, y + .11, 1.42), (x * 1.3, y + .21, 1.45), r, 5, .9, .5, .8, .6, mirror=True)
    horn(m, [(.07, .75, 1.30), (.20, .93, 1.24), (.08, 1.09, 1.14)], .046, n=6, sides=6, mirror=True)
    for y, r in ((-.44, .046), (-.57, .039), (-.69, .031)): pore(m, b, y, .62, r, 'flesh', 'crystal_l', 1.7, 10, mirror=True, off=.066)
    leg(m, 'front leg', (.28, .58, 1.34), (.68, .60, 2.02), (.78, .59, -.07), 0, .105, spike=.38, toe=.19, shell='team', front=True, joint=.55); leg(m, 'hind leg', (.28, -.60, 1.34), (.80, -.62, 2.02), (.975, -.61, -.07), .5, .105, spike=.38, toe=.19, shell='team', joint=.55)
    # turret
    y0, lift = -.06, V((0, 0, .28)); rings(m, 'flesh', [(.36, 1.48), (.27, 1.60), (.24, 1.72), (.27, 1.81)], 16, (0, y0, 0)); rings(m, 'bone', [(.265, 1.67), (.30, 1.70), (.295, 1.75), (.25, 1.77)], 16, (0, y0, 0), smooth=80)
    t = m.part('turret', 'turret', (0, y0, 1.84)); first, marks = m.count(), len(m.marks); lathe(m, 'flesh', [(.27, 0), (.30, .05), (.23, .12), (.18, .20)], (0, y0, 1.53), sides=16, part=t, smooth=60)
    for q in (0, 1): f = petal([(.16, y0 + .22 - .10 * q, 1.62), (.30 + .02 * q, y0 + .04 - .12 * q, 1.80), (.25, y0 - .22 - .12 * q, 1.98), (.18, y0 - .46 - .12 * q, 2.10)], prof((0, .12), (.5, .22), (1, .006)), (1, .2, .5), .35); plate(m, ('team', 'shell')[q], f, n=(7, 4), off=-.03 * q, thick=.035, inner=('flesh', 'mauve')[q], rim=('bone', 'mauve')[q], lip=.018, turns=2, part=t, mirror=True)
    # cannon: two tusks bound around a rod of crystals, a glowing sac behind
    g = m.part('gun', 'gun', (0, y0, 2.14), t, (1, 0, 0), .16); path = [(0, -.40, 1.78), (0, .0, 1.90), (0, .74, 2.14), (0, 1.46, 2.60)]; shift = lambda x: [V(p) + V((x, 0, 0)) for p in path]
    limb(m, 'bone', shift(.115), prof((0, .06), (.18, .125), (.6, .095), (1, .012)), 14, 8, .8, UP, part=g, mirror=True); limb(m, 'flesh', path, prof((0, .10), (.5, .06), (1, .02)), 8, 7, part=g)
    [(limb(m, 'shell', [spline(shift(.12), q) for q in (a, (a + e) / 2, e)], prof((0, r * .86), (1, r * 1.06)), 3, 8, .85, UP, part=g, mirror=True, caps=(False, False)), collar(m, shift(.12), e, r * .98, .045, 'mauve', g, True, flat=.85, wide=UP)) for a, e, r in ((.10, .24, .140), (.23, .36, .144), (.35, .47, .136))]
    for s, r in ((.56, .185), (.72, .155), (.86, .118)): p = spline(path, s); d = (spline(path, s + .02) - spline(path, s - .02)).normalized(); limb(m, 'flesh', [p - d * .04, p, p + d * .04], prof((0, r * .85), (.5, r), (1, r * .85)), 2, 10, .72, (1, 0, 0), part=g, caps=(False, False)); horn(m, [p + V((0, 0, r * .4)), p + V((0, -.03, r * 1.1)), p + V((0, -.12, r * 1.7))], .036, n=3, sides=5, part=g)
    for s, l in ((.50, .24), (.64, .24), (.78, .22)): p = spline(path, s) + V((0, 0, .05)); d = (spline(path, s + .05) - spline(path, s - .05)).normalized(); gem(m, p, p + d * l + V((0, 0, .02)), .085, 5, .7, .4, .75, .75, part=g, seed=int(s * 50))
    e = spline(path, .97); d = (V(path[-1]) - spline(path, .95)).normalized(); gem(m, spline(path, .84), e + d * .16, .092, 6, .6, .45, .75, .7, part=g); m.mark('muzzle', e + d * .18, g, d)
    s = V((0, -.32, 1.82)); limb(m, 'flesh', [s + V((0, .14, .02)), s, s + V((0, -.12, .01)), s + V((0, -.21, .06))], prof((0, .12), (.4, .180), (.8, .12), (1, .03)), 8, 10, part=g)
    for a in (-1, 1):
        for q in (0, 1): f = petal([s + V((.05, .16 - .11 * q, .18)), s + V((.12, .02 - .09 * q, .205 - .02 * q)), s + V((.10, -.14 - .09 * q, .15))], prof((0, .06), (.5, .11), (1, .005)), (.5, 0, 1), .5); plate(m, ('shell', 'mauve')[q], f, n=(5, 3), off=.012 * (1 - q), thick=.025, lip=.014, turns=2, part=g, mirror=True) if a > 0 else None
    for y, r in ((.05, .044), (-.05, .038), (-.13, .030)): p = s + V((.18 - .02 * (y < -.1), y, .0)); gem(m, p - V((.05, 0, 0)), p + V((.055, 0, .03)), r, 6, 1., .5, .8, .7, part=g, mirror=True)
    horn(m, [s + V((.08, -.10, .12)), s + V((.17, -.22, .24)), s + V((.14, -.28, .46))], .05, n=6, sides=6, part=g, mirror=True)
    place(m, first, Matrix.Translation(lift))
    for k in m.marks[marks:]: k['at'] = tuple(V(k['at']) + lift)
    m.mark('exhaust', (0, -.6, 1.4), aim=(0, -1, .1)); m.mark('smoke', (0, 0, 1.6)); m.mark('smoke', (.2, -.3, 1.6)); return m


def ch_lance():
    m = Grown('ch_lance', 14)
    b = body((-1.50, .06, .62, .05, .05), (-1.24, .40, .62, .22, .16), (-.70, .70, .60, .34, .24), (-.20, .72, .58, .32, .24), (.20, .52, .56, .24, .18), (.50, .26, .54, .14, .12), (.62, .08, .52, .06, .05)); plate(m, 'flesh', b, (-1.5, .62), (0, 1.7), (10, 7), bare='all', mirror=True)
    # back: overlapping cases that open around the root of the lance
    for i, (y, w) in enumerate(((-.02, 1.), (-.40, .98), (-.78, .90), (-1.10, .74))):
        f = petal([(.20 * w, y + .16, .98 - .03 * i), (.52 * w, y + .06, .92 - .03 * i), (.82 * w, y - .10, .70), (1.0 * w, y - .36, .44)], prof((0, .20), (.45, .27), (.8, .15), (1, .006)), (.35, .32, 1), .34, .1)
        plate(m, 'shell', f, n=(10, 6), off=.02, thick=.04, lip=.022, steps=([.36, .68], .02), bands=[(.68, 'shell'), (1, 'bone')], bare='s0 t0', turns=2, mirror=True)
        if i in (0, 1, 2): plate(m, 'team', f, (.10, .60), (lambda u: -.35 + .3 * (2 * u - 1) ** 2, lambda u: .72 - .3 * (2 * u - 1) ** 2), (5, 4), .055, .03, lip=.016, turns=2, mirror=True)
    plate(m, 'mauve', b, (lambda v: .60 - .08 * v * v, lambda v: .22 - .12 * v * v), (0, 1.12), (5, 6), lambda u, v: .02 + .03 * u, .035, rim='bone', lip=.022, turns=2, bare='t0', steps=([.5], .016), mirror=True); pore(m, b, .43, .48, .040, 'flesh', 'crystal_l', 2., 10, mirror=True, off=.055)
    horn(m, [(.07, .56, .50), (.20, .72, .46), (.16, .90, .42), (.05, .98, .40)], .050, .006, .7, n=7, sides=7, flat=.7, wide=(1, 0, 0), mirror=True)
    skirt = petal([(.66, .24, .54), (.78, -.40, .54), (.62, -1.30, .52)], .24, arch=.3); plate(m, 'flesh', skirt, n=(5, 2), bare='all', mirror=True); limb(m, 'glow', [(.86, .06, .52), (.93, -.50, .52), (.80, -1.10, .50), (.52, -1.44, .50)], .046, 9, 6, mirror=True)
    plate(m, 'shell', petal([(0, -1.18, .84), (0, -1.36, .72), (0, -1.52, .50)], prof((0, .26), (.5, .19), (1, .008)), arch=.4, keel=.1), t=(0, -1), n=(6, 4), lip=.02, steps=([.6], .016), bands=[(.6, 'shell'), (1, 'bone')], bare='s0 t0', mirror=True)
    for y, z, l in ((-.52, .98, .42), (-.80, .94, .58), (-1.06, .86, .46)): horn(m, [(.10, y, z - .05), (.15, y - .10, z + .16), (.19, y - .16 - l * .3, z + l)], .068, n=5, sides=6, mirror=True)
    # lance
    g = m.part('lance', 'gun', (0, -.30, .92), 0, (1, 0, 0), .22); gem(m, (0, -.70, .94), (0, 1.50, .86), .205, 8, .45, .34, .62, .66, part=g); m.mark('muzzle', (0, 1.52, .86), g)
    for a, r, l in ((35, .070, .80), (145, .070, .72), (90, .080, .95)): o = V((math.cos(math.radians(a)) * .14, 0, math.sin(math.radians(a)) * .14)); gem(m, V((0, -.62, .94)) + o, V((0, -.62 + l, .93)) + o * 1.7, r, 5, .6, .35, .7, .7, part=g, seed=a)
    h = body((-1.02, .05, .96, .05, .05), (-.80, .22, .95, .20, .14), (-.52, .33, .94, .27, .18), (-.26, .25, .94, .20, .14)); plate(m, 'flesh', h, (-1.0, -.24), (0, 1.8), (6, 7), bare='all', part=g, mirror=True)
    plate(m, 'shell', h, (lambda v: -.24 - .10 * v * v, lambda v: -1.08 + .20 * v), (0, 1.15), (8, 6), .02, .035, rim='bone', lip=.022, turns=2, bare='t0', steps=([.34, .67], .020), part=g, mirror=True)
    for a in (20, 90, 160): u = V((math.cos(math.radians(a)), 0, math.sin(math.radians(a)))); c = V((0, 0, .93)); horn(m, [c + u * .22 + V((0, -.52, 0)), c + u * .34 + V((0, -.20, 0)), c + u * .29 + V((0, .14, 0)), c + u * .20 + V((0, .36, 0))], .062, .010, .7, n=7, sides=7, part=g)
    # claws
    j = m.part('claw', 'sway', (.56, .02, .66), axis=(0, 0, 1), value=5); w = prof((0, .17), (.3, .24), (.65, .17), (1, .008)); k = claw(m, [(.50, -.06, .70), (.92, .30, .80), (.98, .84, .78), (.68, 1.30, .72), (.26, 1.56, .68)], w, lambda s: (.9 - .5 * s, .6 * s, 1), .62, .12, (12, 6), ([.18, .36, .54, .70], .022), ((.54, 'shell'), (.70, 'mauve'), (1, 'bone')), .035, .022, layers=5, light=False, part=j, mirror=True)
    lathe(m, 'flesh', [(0, -.16), (.15, -.10), (.18, 0), (.15, .10), (0, .16)], (.56, .02, .68), sides=10, part=j, mirror=True, smooth=80); thorns(m, k, [(.26, -.1), (.42, -.1)], .16, .044, (0, -.3, .4), part=j, mirror=True)
    for s, l in ((.56, .20), (.70, .17), (.82, .12)): p = k.at(s, .9) if (k.at(s, .9) - V((0, .9, .7))).length < (k.at(s, -.9) - V((0, .9, .7))).length else k.at(s, -.9); horn(m, [p + V((.03, 0, 0)), p + V((-l * .6, -.01, .02)), p + V((-l, .05, .02))], .042, n=3, sides=5, part=j, mirror=True)
    m.mark('exhaust', (0, -1.5, .6), aim=(0, -1, .2)); m.mark('smoke', (.4, -.6, 1.0)); m.mark('smoke', (-.3, .1, .9)); return m


def ch_gunship():
    m = Grown('ch_gunship', 15)
    b = body((-1.02, .05, .50, .05, .05), (-.75, .22, .50, .16, .14), (-.20, .38, .48, .26, .20), (.40, .36, .46, .24, .20), (.82, .22, .43, .15, .14), (1.04, .07, .41, .05, .05)); plate(m, 'flesh', b, (-1.02, 1.04), (0, 1.8), (10, 7), bare='all', mirror=True)
    # wings: three shells side by side on dark skin, the light shines through the gaps
    w = m.part('wing', 'sway', (.34, .0, .50), axis=(0, 1, 0), value=6); front, rear = prof((0, .66), (.3, .56), (.7, .26), (1, .006)), prof((0, .72), (.3, .60), (.7, .34), (1, .006))
    f = petal([(.26, .12, .60), (.80, .04, .68), (1.30, -.26, .58), (1.68, -.86, .34)], (front, rear), (.10, 0, 1), lambda s: .16 + .1 * s)
    plate(m, 'vein', f, n=(10, 8), thick=.05, bare='all', part=w, mirror=True)
    for i, (a, e) in enumerate(((-1.0, -.44), (-.30, .20), (.36, 1.0))):
        plate(m, 'shell', f, (0, 1), (a, e), (12, 3), .035, .03, rim={'t0': 'bone'} if i == 0 else 'mauve', lip=.024 if i == 0 else .016, turns=2, bare='s0', steps=([.24, .48, .72], .018), bands=[(.48, 'shell'), (.72, 'team'), (1, ('bone', 'mauve', 'mauve')[i])], part=w, mirror=True)
    for t in (-.37, .28): ridge(m, 'glow', f, [(.06, t), (.5, t), (.92, t)], .046, .012, 10, sides=3, part=w, mirror=True)
    horn(m, [f.at(s, -1) + V((0, .02, 0)) for s in (0, .2, .4, .6, .8, 1)] + [V((1.70, -1.12, .28))], .052, .008, .5, n=14, sides=7, part=w, mirror=True)
    for s, l in ((.34, .24), (.54, .22), (.74, .18)): p = f.at(s, .97); horn(m, [p + V((0, .06, 0)), p + V((.02, -l * .5, 0)), p + V((.07, -l, -.03))], .036, n=4, sides=6, part=w, mirror=True)
    # back plates, eyes, head lobes
    for i in range(4): y = .86 - .42 * i; plate(m, ('mauve', 'shell', 'shell', 'shell')[i], b, (lambda v, y=y: y - .10 * v * v, lambda v, y=y: y - .50 + .06 * v * v), (0, 1.02), (4, 6), lambda u, v: .02 + .04 * u, .03, rim='bone', lip=.020, turns=2, bare='t0', mirror=True)
    horn(m, [(.12, .88, .44), (.30, 1.06, .44), (.35, 1.16, .38), (.26, 1.25, .30)], .070, .008, .6, n=8, sides=7, flat=.6, wide=(1, 0, 0), mirror=True); pore(m, b, .82, .56, .042, 'flesh', 'crystal_l', 2.2, 10, mirror=True, off=.05); gem(m, (.06, .96, .42), (.08, 1.16, .39), .040, 5, .8, .3, .7, .7, mirror=True)
    for y, l in ((-.10, .24), (-.40, .22), (-.66, .16)): horn(m, [(0, y, .70), (0, y - .10, .84), (0, y - .26, .74 + l)], .045, n=4, sides=6)
    horn(m, [(0, -.90, .50), (0, -1.10, .50), (0, -1.26, .58)], .055, n=5, sides=7)
    # emitters: crystals in bone cups that reach out in front of the wings
    e = (.78, .40, .36); lathe(m, 'shell', [(.05, -.34), (.12, -.20), (.145, 0), (.13, .12), (.10, .14)], e, axis='y', sides=12, part=w, mirror=True, smooth=60); lathe(m, 'bone', [(.10, .10), (.14, .13), (.12, .19), (.08, .16)], e, axis='y', sides=12, part=w, mirror=True, smooth=80); gem(m, (.78, .46, .36), (.78, .98, .33), .085, 6, .8, .3, .65, .7, part=w, mirror=True)
    for s in (1, -1): m.mark('muzzle', (.78 * s, 1.0, .33), w)
    lathe(m, 'flesh', [(.05, .02), (.24, .05), (.20, .14), (.10, .26)], (0, -.1, .08), sides=12, smooth=60); gem(m, (0, -.1, .16), (0, -.1, .0), .12, 6)
    m.mark('exhaust', (0, -1.1, .5), aim=(0, -1, .1)); m.mark('smoke', (.3, 0, .7)); m.mark('smoke', (-.6, -.2, .6)); return m


def mound(m, radius, lobes=8, depth=.10, inner=.5, high=.16, steps=(4, .03), n=40, lip=.04, square=0., phase=0., vein=0, sway=.03):
    """The ground a building grows from: overlapping growths with a bone rim, light in the cracks around the middle (the share `vein`). radius: number, then with lobes (one points to the front if phase = 0), or a function of the angle."""
    wide = radius if callable(radius) else lambda a: radius * (1 - depth + depth * abs(math.cos(math.radians(lobes * (a - 90) / 2 + phase))) ** .7) * (1 + square * math.sin(math.radians(2 * a)) ** 2)
    rise = lambda s: high - (high - .05) * max(0, (s - inner) / (1 - inner)) ** 1.5; bend = lambda s, a: sway * math.sin(math.radians(5 * a) + 9 * s) * math.sin(math.radians(3 * a) + 4 * s) * 4 * (1 - s) / (1 - inner)
    g = Skin(lambda s, t: polar(wide(90 * t) * (s + bend(s, 90 * t)), 90 * t, rise(s)), lambda s, t: UP); plate(m, 'mound', g, (inner, 1), (-1, 1), (steps[0], n), thick=.05, rim='bone', lip=lip, bare='s0 t0 t1', steps=steps, bands=[(vein, 'vein'), (1, 'mound')] if vein else None, turns=2, mirror=True); return g


def rings(m, material, rows, n=24, at=(0, 0, 0), part=0, smooth=70, turn=0.):
    """Turned skin that looks up and outwards: rows of (radius, height), from below or from outside inwards. No caps."""
    raw(m, material, [V(at) + polar(r, 360 * (i + turn) / n, z) for r, z in rows for i in range(n)], [[a * n + i, a * n + (i + 1) % n, (a + 1) * n + (i + 1) % n, (a + 1) * n + i] for a in range(len(rows) - 1) for i in range(n)], part, False, smooth)


def whorl(m, make, angles, name, kind, pivot, axis=(0, 1, 0), value=3.):
    """A ring of equal moving parts. make(part) builds the one that points along +x; angles: (degrees, single), single = it sits on the middle line and has no mirrored twin."""
    first = m.count(); last = first
    for i, (a, single) in enumerate(angles):
        turn = Matrix.Rotation(math.radians(a), 4, 'Z'); part = m.part(name, kind, turn @ V(pivot), axis=turn @ V(axis), value=val(value, i))
        if i: copy(m, first, last, a - angles[0][0], single, part=part); continue
        make(part); last = m.count(); place(m, first, turn)
        for s in m.solids[first:last]: s['half'] = s['half'] and not single


def blob(m, material, at, across, along, axis=(0, 0, 1), n=(10, 6), part=0, mirror=False):
    """An egg."""
    k = V(axis).normalized(); u = k.orthogonal().normalized(); w = k.cross(u); c, r = n; at = V(at); q = [mix(.10, math.pi - .10, i / r) for i in range(r + 1)]
    verts = [at - k * along * math.cos(a) + (u * math.cos(TAU * h / c) + w * math.sin(TAU * h / c)) * across * math.sin(a) for a in q for h in range(c)]
    raw(m, material, verts, [[i * c + h, i * c + (h + 1) % c, (i + 1) * c + (h + 1) % c, (i + 1) * c + h] for i in range(r) for h in range(c)] + [list(range(c))[::-1], list(range(r * c, r * c + c))], part, mirror, 80)


def hoop(m, material, at, normal, R, r, arc=(0, 360), n=24, sides=6, flat=1., wide=None, **k):
    """A ring or a piece of one."""
    d = V(normal).normalized(); u = (V((1, 0, 0)) - d * d.x).normalized(); w = d.cross(u); limb(m, material, [V(at) + (u * math.cos(math.radians(mix(*arc, i / n))) + w * math.sin(math.radians(mix(*arc, i / n)))) * R for i in range(n + 1)], r, n, sides, flat, wide or d, caps=(False, False), **k)


def talon(m, r0, r1, r=.14, angle=0., z=.34, **k):
    """A root that grips the ground."""
    horn(m, [polar(r0, angle, z), polar(mix(r0, r1, .55), angle, z * .95), polar(r1, angle, .0)], r, .02, .6, n=5, sides=7, mirror=True, **k)


def tusk(m, path, r, n=8, sides=5, part=0, mirror=False, seed=1, power=.7):
    """A curved crystal: long flat facets that run along a bent axis, each broken twice at its own height."""
    X = [spline(path, i / n) for i in range(n + 1)]; rnd = random.Random(seed); verts = []; u = None; kinds = {}; cuts = [(rnd.uniform(.12, .34), rnd.uniform(.52, .80)) for _ in range(sides)]
    for i, p in enumerate(X):
        d = (X[min(i + 1, n)] - X[max(i - 1, 0)]).normalized(); u = d.orthogonal() if u is None else u; u = (u - d * u.dot(d)).normalized(); w = d.cross(u); q = max(.004, r * max(0, 1 - i / n) ** power); verts += [p + (u * math.cos(TAU * k / sides) + w * math.sin(TAU * k / sides)) * q for k in range(sides)]
    for i in range(n):
        for k in range(sides): kinds.setdefault(('crystal', 'crystal_l', 'crystal_d')[(k + sum(i / n >= c for c in cuts[k])) % 3], []).append([i * sides + k, i * sides + (k + 1) % sides, (i + 1) * sides + (k + 1) % sides, (i + 1) * sides + k])
    for material, faces in kinds.items(): raw(m, material, verts, faces, part, mirror, 5)


def ch_turret():
    m = Grown('ch_turret', 31, 1.7); mound(m, .79, 6, .12, .45, .14, (3, .022), 30, .026)
    # crown of open petals: dark, a light seam, a band of colour, bone tips; thorns between them
    rings(m, 'flesh', [(.46, .10), (.40, .24), (.30, .34), (.25, .44)], 18); first = m.count()
    f = petal([(.24, 0, .20), (.44, 0, .28), (.62, 0, .33), (.77, 0, .49)], prof((0, .13), (.45, .235), (.75, .15), (1, .006)), lambda s: (-.2 - .7 * s, 0, 1), -.16, .08); plate(m, 'shell', f, n=(9, 5), thick=.03, inner='flesh', rim='mauve', lip=.018, turns=2, bare='s0', steps=([.26, .46, .74], .014), bands=[(.46, 'shell'), (.74, 'team'), (1, 'bone')])
    ridge(m, 'glow', f, [(.06, 0), (.24, 0), (.42, 0)], .026, .014, 6, sides=3); place(m, first, Matrix.Rotation(math.radians(30), 4, 'Z')); last = m.count(); [copy(m, first, last, a) for a in range(60, 360, 60)]
    first = m.count(); horn(m, [(.40, 0, .20), (.58, 0, .24), (.70, 0, .40)], .050, n=5, sides=6); last = m.count(); [copy(m, first, last, a) for a in range(60, 360, 60)]
    # stalk in segments like a scorpion's tail: back, up and over
    t = m.part('turret', 'turret', (0, 0, .42)); lathe(m, 'flesh', [(.25, 0), (.29, .04), (.25, .10), (.17, .16)], (0, 0, .40), sides=14, part=t)
    path = [(0, .04, .46), (0, -.20, .64), (0, -.36, .94), (0, -.27, 1.20), (0, -.06, 1.30)]; r = prof((0, .215), (.4, .170), (1, .135)); limb(m, 'flesh', path, lambda s: r(s) * .86, 12, 8, wide=(1, 0, 0), part=t)
    for i in range(6):
        a, e = i / 6, (i + 1) / 6 + .03; k = r((a + e) / 2); p = spline(path, (a + e) / 2); w = (spline(path, e) - spline(path, a)).normalized(); u = V((0, -w.z, w.y)); limb(m, ('shell', 'mauve')[i % 2], [spline(path, mix(a, e, q)) for q in (0, .5, 1)], prof((0, k * 1.26), (.55, k * 1.14), (1, k * .96)), 3, 10, .94, (1, 0, 0), caps=(False, False), part=t)
        horn(m, [p + u * k, p + u * (k + .08) + w * .02, p + u * (k + .13) + w * .12], .048, n=3, sides=6, part=t)
        if i in (1, 3): horn(m, [p + V((k * .9, 0, 0)), p + V((k + .10, 0, .03)), p + V((k + .15, 0, .16))], .044, n=4, sides=6, part=t, mirror=True)
    # bud at its end with the crystal stinger
    g = m.part('gun', 'gun', (0, -.06, 1.30), t, (1, 0, 0), .10); h = body((-.30, .04, 1.31, .05, .05), (-.16, .18, 1.32, .16, .12), (.04, .25, 1.32, .19, .15), (.22, .19, 1.33, .15, .12), (.34, .12, 1.34, .09, .08)); plate(m, 'flesh', h, (-.30, .34), (0, 1.9), (6, 6), bare='all', part=g, mirror=True)
    plate(m, 'shell', h, (lambda v: .31 - .10 * v * v, lambda v: -.36 + .14 * v ** 1.3), (.16, 1.45), (7, 6), .02, .028, rim={'t0': 'bone', 't1': 'bone', 's0': 'bone', 's1': 'mauve'}, lip=.018, turns=2, steps=(3, .014), part=g, mirror=True)
    plate(m, 'team', h, (.22, -.24), (lambda u: .36 + .22 * (2 * u - 1) ** 2, lambda u: 1.12 - .30 * (2 * u - 1) ** 2), (6, 4), .050, .028, rim='mauve', lip=.014, turns=2, part=g, mirror=True)
    for y, q, l in ((-.16, .040, .13), (-.02, .050, .16), (.13, .044, .13)): gem(m, (0, y, 1.47), (0, y - .05, 1.47 + l), q, 5, part=g, seed=int(y * 100) + 40)
    tusk(m, [(0, .20, 1.34), (0, .45, 1.42), (0, .67, 1.37), (0, .81, 1.16)], .150, 10, 5, part=g, power=.58); m.mark('muzzle', (0, .82, 1.15), g, V((0, .9, -.4)).normalized())
    lathe(m, 'bone', [(.13, -.03), (.185, .02), (.165, .08), (.12, .07)], (0, .28, 1.36), axis='y', sides=12, part=g, smooth=80); horn(m, [(.12, .26, 1.34), (.25, .44, 1.38), (.20, .64, 1.30), (.08, .74, 1.14)], .048, .006, .7, n=8, sides=6, part=g, mirror=True)
    m.mark('smoke', (0, -.1, .8)); return m


def ch_aaturret():
    m = Grown('ch_aaturret', 32, 1.7); mound(m, .79, 5, .12, .45, .14, (3, .022), 30, .026)
    rings(m, 'flesh', [(.40, .10), (.36, .26), (.27, .44), (.25, .56)], 18); talon(m, .30, .78, .080, -18, .22); talon(m, .30, .78, .080, 54, .22); horn(m, [polar(.30, -90, .22), polar(.56, -90, .21), polar(.78, -90, 0)], .080, .015, .6, n=5, sides=7)
    # calyx: five dark leaves that lean outwards, seen from above as a star
    t = m.part('turret', 'turret', (0, 0, .56)); lathe(m, 'flesh', [(.24, 0), (.27, .04), (.20, .10), (.15, .18)], (0, 0, .54), sides=16, part=t)
    first = m.count(); f = petal([(.12, 0, .62), (.36, 0, .74), (.60, 0, .84), (.78, 0, 1.06)], prof((0, .10), (.45, .25), (.8, .12), (1, .006)), lambda s: (-.3 - .5 * s, 0, 1), -.18, .08); plate(m, 'shell', f, n=(9, 5), thick=.03, inner='mauve', rim='bone', lip=.018, turns=2, bare='s0', steps=([.42, .74], .014), bands=[(.42, 'shell'), (.74, 'team'), (1, 'bone')], part=t); ridge(m, 'glow', f, [(.10, 0), (.3, 0), (.42, 0)], .024, .012, 6, sides=3, part=t); place(m, first, Matrix.Rotation(math.radians(90), 4, 'Z')); last = m.count()
    for a in range(1, 5): copy(m, first, last, 72 * a)
    # five needles that rise together; at rest they point forwards and up
    c = V((0, 0, .84)); g = m.part('gun', 'gun', c, t, (1, 0, 0), .10); first = m.count(); lean = Matrix.Translation(c) @ Matrix.Rotation(math.radians(48 - 90), 4, 'X') @ Matrix.Translation(-c); rings(m, 'flesh', [(.17, .70), (.23, .80), (.19, .90), (.06, .96)], 14, part=g)
    for i in range(5):
        a = 90 + 72 * i + 36; o = polar(.115, a, .86); d = (polar(.50, a) + UP).normalized(); u = polar(1, a); limb(m, 'bone', [o - d * .02, o + d * .07, o + d * .17], prof((0, .055), (.5, .080), (1, .056)), 3, 8, part=g, caps=(False, False)); gem(m, o + d * .04, o + d * .82, .068, 6, .8, .3, .62, .66, seed=i, part=g)
        horn(m, [o + u * .06 + d * .04, o + u * .14 + d * .22, o + u * .07 + d * .46], .036, n=5, sides=5, part=g); m.mark('muzzle', lean @ (o + d * .83), g, lean.to_3x3() @ d)
    gem(m, (0, 0, .92), (0, 0, 1.18), .07, 6, .8, .4, .7, .8, part=g); place(m, first, lean); m.mark('smoke', (0, 0, .8)); return m


def ch_coil():
    m = Grown('ch_coil', 33, 1.7); mound(m, .99, 6, .12, .45, .15, (3, .026), 34, .032); disc(m, 'flesh', .48, (0, 0, .165), 16)
    for a in (-60, 0, 60): talon(m, .34, .98, .11, a, .32)
    # stalk: three strands twisted around a glowing core
    limb(m, 'glow', [(0, 0, 1.9), (0, 0, .2)], .15, 3, 8, wide=(1, 0, 0), caps=(False, False)); first = m.count(); turnings = .62; strand = lambda s, o=0.: polar(prof((0, .32), (.35, .19), (.75, .18), (1, .27))(s) + o, 360 * turnings * s, mix(.10, 2.05, s))
    limb(m, 'shell', [strand(i / 9) for i in range(10)], prof((0, .24), (.3, .165), (.8, .13), (1, .09)), 20, 9, .82, (1, 0, 0), caps=(False, True)); limb(m, 'bone', [strand(i / 9, .14 - .03 * i / 9) for i in range(10)], prof((0, .02), (.2, .052), (.8, .042), (1, .01)), 18, 5, caps=(False, False)); last = m.count()
    for a in (120, 240): copy(m, first, last, a)
    for s in (.22, .42, .62): p = strand(s, .12); u = V((p.x, p.y, 0)).normalized(); first = m.count(); horn(m, [p - u * .04, p + u * .11 + UP * .05, p + u * .17 + UP * .20], .052, n=4, sides=6); last = m.count(); [copy(m, first, last, a) for a in (120, 240)]
    # cup that opens like a flower, horns around the sphere
    rings(m, 'flesh', [(.20, 1.86), (.34, 2.02), (.37, 2.16), (.24, 2.24), (.02, 2.18)], 18); first = m.count(); f = petal([(.18, 0, 1.76), (.44, 0, 1.92), (.68, 0, 2.10), (.84, 0, 2.38)], prof((0, .13), (.5, .30), (.8, .17), (1, .008)), lambda s: (.2 - 1.3 * s, 0, 1), -.16, .08); plate(m, 'shell', f, n=(9, 5), thick=.035, inner='flesh', rim='bone', lip=.024, turns=2, bare='s0', steps=([.30, .80], .018), bands=[(.30, 'shell'), (.80, 'team'), (1, 'bone')]); place(m, first, Matrix.Rotation(math.radians(30), 4, 'Z')); last = m.count()
    for a in (120, 240): copy(m, first, last, a)
    path = [(.24, 0, 2.00), (.60, 0, 2.18), (.70, 0, 2.62), (.44, 0, 3.02), (.18, 0, 3.16)]; first = m.count(); horn(m, path, .125, .012, .7, n=12, sides=8, flat=.7, wide=(0, 1, 0)); limb(m, 'team', [spline(path, q) for q in (.02, .14, .28, .42)], prof((0, .140), (.6, .138), (1, .122)), 6, 8, .76, (0, 1, 0)); collar(m, path, .42, .118, .06, 'mauve', flat=.76, wide=(0, 1, 0)); place(m, first, Matrix.Rotation(math.radians(90), 4, 'Z')); last = m.count()
    for a in (120, 240): copy(m, first, last, a)
    o = m.part('sphere', 'float', (0, 0, 2.62), axis=(0, 0, 1), value=.04); orb(m, (0, 0, 2.62), .30, o); m.mark('muzzle', (0, 0, 2.62), o, (0, 1, 0)); m.mark('smoke', (0, 0, 1.2)); m.mark('lamp', (0, .6, 2.6)); return m


def ch_prism():
    m = Grown('ch_prism', 34, 1.7); mound(m, .99, 4, .14, .45, .15, (3, .026), 34, .032)
    # root stock with folds, light in its mouth
    rings(m, 'flesh', [(.62, .10), (.50, .30), (.40, .46), (.40, .58)], 20); rings(m, 'bone', [(.39, .56), (.42, .62), (.36, .67), (.29, .65), (.28, .56)], 20, smooth=80); disc(m, 'glow', .29, (0, 0, .60), 18, lift=.03)
    first = m.count(); horn(m, [polar(.38, 45, .60), polar(.50, 45, .44), polar(.66, 45, .26), polar(.96, 45, .02)], .085, .015, .6, 'shell', n=7, sides=7, mirror=True); last = m.count(); copy(m, first, last, -90); horn(m, [(0, .38, .60), (0, .50, .44), (0, .66, .26), (0, .96, .02)], .085, .015, .6, 'shell', n=7, sides=7)
    # two blades like a pair of open hands, turned a little to the front, so that the light on their inner sides shows
    first = m.count(); path = [(.50, 0, .08), (.72, 0, .80), (.76, 0, 1.75), (.62, 0, 2.70), (.38, 0, 3.45), (.20, 0, 4.0)]; w = prof((0, .36), (.2, .46), (.55, .36), (.80, .17), (.92, .06), (1, .006)); k = claw(m, path, w, (1, 0, .15), lambda s: .40 + .5 * s * s, .18, (16, 6), (8, .028), ((.30, 'shell'), (.74, 'team'), (.80, 'mauve'), (1, 'bone')), .05, .034, layers=8, mirror=True)
    plate(m, 'mauve', k, (.05, .33), (lambda u: -.66 + .40 * (2 * u - 1) ** 2, lambda u: .66 - .40 * (2 * u - 1) ** 2), (7, 5), .060, .035, rim='bone', lip=.022, turns=2, mirror=True)
    for s, l in ((.20, .22), (.36, .20), (.52, .17)): [horn(m, [k.at(s, q * .9), k.at(s, q * 1.0) + V((.05, q * l * .6, .05)), k.at(s, q * 1.0) + V((.03, q * l, .16))], .052, n=4, sides=6, mirror=True) for q in (-1, 1)]
    for z, x in ((1.15, .56), (2.35, .52)): horn(m, [(x + .08, 0, z), (x - .10, 0, z + .03), (x - .24, 0, z + .14)], .065, n=4, sides=6, mirror=True)
    talon(m, .60, .99, .11, 0, .34); place(m, first, Matrix.Rotation(math.radians(-14), 4, 'Z'))
    # prism and what circles around it
    o = m.part('prism', 'float', (0, 0, 2.1), axis=(0, 0, 1), value=.06); gem(m, (0, 0, .98), (0, 0, 3.36), .36, 6, .10, .42, .60, .92, part=o); m.mark('muzzle', (0, 0, 2.2), o, (0, 1, 0))
    r = m.part('shards', 'spin', (0, 0, 1.5), axis=(0, 0, 1), value=.12)
    for a in (0, 120, 240): p = polar(.27, a, .74); gem(m, p, p + V((0, 0, .30)), .058, 5, part=r, seed=a)
    m.mark('smoke', (.6, 0, 1.2)); m.mark('lamp', (0, .6, 2.0)); return m


def ch_power():
    m = Grown('ch_power', 35, 1.7); mound(m, 1.58, 8, .10, .36, .16, (4, .03), 40, .04)
    # well: a fleshy cup with a bone lip, light inside
    rings(m, 'flesh', [(.74, .12), (.60, .36), (.62, .62), (.70, .80)], 24); rings(m, 'bone', [(.68, .78), (.73, .86), (.66, .93), (.56, .90), (.54, .80)], 24, smooth=80); rings(m, 'flesh', [(.56, .84), (.42, .70), (.36, .66)], 24); disc(m, 'glow', .38, (0, 0, .67), 20, lift=.04)
    first = m.count(); horn(m, [polar(.60, 22.5, .92), polar(.44, 22.5, .84), polar(.24, 22.5, .75)], .055, .010, .5, 'bone', n=4, sides=5, mirror=True); last = m.count()
    for a in (45, -45, -90): copy(m, first, last, a)
    # leaves: four tall ones on the corners, four low ones between, dark, each with a light seam, a band of colour and a bone tip
    def leaves(path, w, tone, arch, rows): return lambda part: leaf(m, petal(path, w, lambda s: (-.9 + 1.7 * s, 0, 1), arch, .06), .18, .44, (rows, 3), steps=([.22, .44, .62, .80], .024), bands=[(.44, 'shell'), (.80, tone), (1, 'bone')], part=part, mirror=True)
    whorl(m, leaves([(.58, 0, .46), (.90, 0, 1.10), (1.30, 0, 1.66), (1.74, 0, 1.80), (2.10, 0, 1.40)], prof((0, .20), (.40, .42), (.75, .24), (1, .008)), 'team', -.24, 11), [(45, False), (-45, False)], 'tall leaf', 'sway', (.58, 0, .48), value=lambda i: 2.6 + .4 * i)
    whorl(m, leaves([(.60, 0, .44), (.90, 0, .86), (1.24, 0, .92), (1.54, 0, .52)], prof((0, .18), (.45, .34), (.8, .17), (1, .008)), 'mauve', -.16, 7), [(0, False), (90, True), (-90, True)], 'low leaf', 'sway', (.60, 0, .46), value=lambda i: 2.2 + .3 * i)
    c = m.part('crystal', 'float', (0, 0, 2.0), axis=(0, 0, 1), value=.09); gem(m, (0, 0, 1.14), (0, 0, 2.98), .37, 7, .25, .40, .68, .80, part=c)
    for a, r, z, l in ((30, .15, 1.46, .90), (150, .17, 1.38, 1.06), (265, .14, 1.54, .80)): p = polar(.23, a, z); gem(m, p, p + polar(.30, a, l), r, 5, .4, .35, .7, .8, part=c, seed=a)
    o = m.part('shards', 'spin', (0, 0, 1.4), axis=(0, 0, 1), value=.10)
    for a in (90, 210, 330): p = polar(.70, a, 1.36); gem(m, p, p + V((0, 0, .42)), .080, 5, part=o, seed=a)
    m.mark('smoke', (.6, .3, 1.0)); m.mark('smoke', (-.5, -.4, 1.0)); m.mark('lamp', (0, .8, 1.6)); return m


def ch_refinery():
    m = Grown('ch_refinery', 41, 1.7); mound(m, 2.27, 10, .09, .55, .16, (4, .032), 44, .045, square=.05, vein=.3)
    for a in (-62, -20, 22): talon(m, 1.75, 2.28, .15, a, .34)
    # the hive: a high back in layers, open in front like a gaping mouth
    b = body((-2.02, .28, .12, .50, .1), (-1.62, 1.12, .12, 1.40, .1), (-.95, 1.66, .12, 2.12, .1), (-.15, 1.82, .12, 2.42, .1), (.55, 1.72, .12, 2.18, .1), (1.30, 1.42, .12, 1.55, .1))
    front = lambda v: .42 + .92 * v ** 1.6; plate(m, 'shell', b, (front, -2.02), (0, 1.0), (16, 10), thick=.09, inner='flesh', rim={'s0': 'bone', 't1': 'mauve'}, lip=lambda u, v: .075 if u < .5 else .045, bare='t0 s1', turns=3, steps=(8, .035), mirror=True)
    [plate(m, 'team', b, (y, y - .40), (.08, lambda u: .47 - .10 * (2 * u - 1) ** 2), (4, 5), .080, .05, rim='mauve', lip=.030, turns=2, mirror=True) for y in (.14, -.42, -.98)]
    brow = lambda o: lambda v: front(mix(.12, .92, v)) - o; plate(m, 'team', b, (brow(.09), brow(.36)), (.12, .92), (3, 10), .085, .05, rim='mauve', lip=.030, turns=2, mirror=True)
    # ribs that hold it, glowing sacs that breathe between them
    for i, y in enumerate((.10, -.48, -1.04, -1.54)): limb(m, 'bone', [b.on(y - .16 * (1 - t), t, .05 + .22 * max(0, .25 - t) * 4) for t in (1.0, .82, .60, .38, .20, .10)], lambda s: .13 * (1 - .82 * s ** 1.5), 12, 7, .8, lambda s: (0, 1, 0), part=0, mirror=True)
    for i, (y, t, r) in enumerate(((-.24, .66, .27), (-.80, .64, .27), (-1.32, .62, .22))): p = b.on(y, t, .02); k = b.normal(y, t); q = m.part('sac', 'pump', p, axis=k, value=.05 + .01 * i); blob(m, 'sac', p + k * .02, r, r * .80, k, (12, 6), q, True); hoop(m, 'bone', p + k * .05, k, r * 1.02, .042, n=14, sides=5, mirror=True)
    for y, l in ((.22, .34), (-.35, .40), (-.90, .36)): horn(m, [b.on(y, 0, -.02), b.on(y - .10, 0, l * .6), b.on(y - .34, 0, l)], .09, .012, n=5, sides=6)
    lathe(m, 'flesh', [(.34, -.1), (.30, .10), (.20, .22), (.15, .22), (.12, .08)], b.on(-1.55, 0, 0) + V((0, -.02, 0)), rot=(24, 0, 0), sides=12, smooth=60); disc(m, 'glow', .14, b.on(-1.55, 0, .13) + V((0, -.02, 0)), 10); m.mark('chimney', b.on(-1.55, 0, .3))
    # the mouth: teeth above, tongue with golden ore below, light in the throat
    for v, l in ((.06, .36), (.24, .42), (.44, .40), (.64, .34)): p = b.on(front(v), v, -.05); k = b.normal(front(v), v); horn(m, [p + V((0, -.02, 0)), p + V((0, .16, 0)) - k * l * .55, p + V((0, .12, 0)) - k * l], .075, .010, n=5, sides=6, mirror=True)
    g = petal([(0, -.90, 1.00), (0, -.20, .62), (0, .75, .34), (0, 1.60, .24), (0, 2.24, .08)], prof((0, .80), (.4, 1.02), (.75, .86), (1, .46)), arch=-.10); slit = lambda u: .17 * max(0., 1 - (u / .90) ** 2); plate(m, 'flesh', g, t=(slit, 1), n=(12, 5), thick=.06, rim={'t0': 'mauve', 't1': 'bone', 's1': 'bone'}, lip=.045, bare='s0', steps=(6, .025), mirror=True); plate(m, 'glow', g, (.90, 0), (0, lambda u: slit(.90 * (1 - u)) + .03), (9, 1), -.015, bare='all', mirror=True)
    for s, l in ((.50, .34), (.64, .30), (.78, .24)): p = g.at(s, 1.0); horn(m, [p, p + V((.10, 0, l * .5)), p + V((.02, 0, l))], .070, .010, n=4, sides=6, mirror=True)
    blob(m, 'glow', (0, -.62, 1.0), .60, .40, (0, 1, .1), (14, 6))
    heap(m, (0, .38, .44), .62, .30, 30, .160, 5)
    j = m.part('mandible', 'sway', (1.40, 1.42, .40), axis=(0, 0, 1), value=9); path = [(1.38, 1.34, .36), (1.74, 1.66, .56), (1.62, 2.06, .62), (1.16, 2.26, .52)]; horn(m, path, .17, .012, .7, n=10, sides=8, flat=.75, wide=(1, 1, 0), part=j, mirror=True); limb(m, 'shell', [spline(path, q) for q in (0, .2, .42)], prof((0, .19), (1, .165)), 4, 8, .8, (1, 1, 0), part=j, mirror=True); collar(m, path, .42, .165, .07, 'mauve', j, True, flat=.8, wide=(1, 1, 0))
    for a in (-42, 2): p = polar(2.06, a, .14); cluster(m, p, (p.x * .2, p.y * .2, 1), .11, 4, int(a) + 50, 3.4, mirror=True)
    m.mark('dock', (0, 2.9, 0), aim=(0, -1, 0)); m.mark('smoke', (.8, -.4, 1.9)); m.mark('smoke', (-1.0, .3, 1.6)); m.mark('smoke', (.2, -1.4, 1.6)); m.mark('lamp', (0, 1.6, .9)); return m


def ch_barracks():
    m = Grown('ch_barracks', 42, 1.7); mound(m, 1.87, 8, .10, .50, .16, (4, .03), 40, .04, square=.03); disc(m, 'flesh', .97, (0, 0, .165), 20)
    # a spiral shell: s runs from the tip to the mouth, t from the seam over the shoulder down to the ground; the last bit runs straight to the front
    turnings, growth, axis, way_out = 2.35, 2.05, V((-.40, -.36, 0)), 1.12; size = lambda s: growth ** (-turnings * max(0., 1 - s)); angle = lambda s: -360 * turnings * (1 - s); ahead = lambda s: max(0., (s - .88) / .12); steep = lambda t: math.radians(150 - 208 * t)
    middle = lambda s: axis + polar(size(s), angle(s), .50 + 1.42 * (1 - size(s)) ** .92) + V((0, way_out * ahead(s) ** 1.25, .14 * ahead(s))); tube = lambda s: .70 * size(s) * (1 + .06 * ahead(s) ** 2)
    way = lambda s, t: polar(math.cos(steep(t)), angle(s), math.sin(steep(t)) * (1.06 if t < .7 else 1)); shell = Skin(lambda s, t: middle(s) + way(s, t) * tube(s) * (1 + .10 * math.exp(-((t - .50) / .09) ** 2)), way); last = lambda t0, t1: lambda v: 1 - .018 * max(0., math.sin(steep(mix(t0, t1, v))))
    plate(m, 'shell', shell, (.10, last(.45, 1)), (.45, 1.0), (52, 6), thick=.05, inner='flesh', rim={'s1': 'bone', 't0': 'mauve'}, lip=lambda u, v: .012 + .02 * u, bare='s0 t1', turns=2, steps=(26, .035))
    plate(m, 'mauve', shell, (.10, .37), (.0, .38), (12, 4), thick=.05, lip=.018, bare='s0 t0 s1', turns=2, steps=(6, .03)); plate(m, 'team', shell, (.37, .945), (-.02, .38), (28, 4), .01, .05, rim='mauve', lip=.024, bare='t0 s0 s1', turns=2, steps=(7, .035)); plate(m, 'team', shell, (.935, last(-.46, .47)), (-.46, .475), (6, 8), .045, .06, inner='flesh', rim='bone', lip=.035, bare='s0', turns=2, steps=(3, .03))
    ridge(m, 'glow', shell, [(mix(.965, .12, i / 24), .415) for i in range(25)], lambda g: .045 - .030 * g, -.05, 60, sides=3, taper=0)
    for i in range(9): s = .47 + .052 * i; l = .50 * size(s) + .06; p = shell.on(s, .50, -.03); k = shell.normal(s, .50); horn(m, [p, p + k * l * .6, p + k * l * .8 + V((0, 0, l * .45))], .115 * size(s) + .015, .008, n=4, sides=6)
    # the gate: a round mouth full of light under a hood of horns
    e = V((.60, .84, .78)); R = .70; turn = portal(m, e, 28, R, .45, .115); rim = lambda a, out=0., z=0.: turn @ polar(R + out, a, z)
    for k in range(8): a = 45 * k + 10; limb(m, 'flesh', [rim(a, -.10, -.20), rim(a + 7, -.26, -.27), rim(a + 18, -.50, -.30)], prof((0, .23), (.5, .14), (1, .012)), 5, 6, .30, turn.to_3x3() @ polar(1, a + 100)); ridge_ = [rim(a, -.13, -.13), rim(a + 7, -.27, -.215), rim(a + 18, -.49, -.27)]; limb(m, 'mauve', ridge_, prof((0, .034), (.6, .024), (1, .006)), 5, 5)
    for a, l in ((-90, .46), (-56, .42), (-124, .42), (-24, .34), (-156, .34)): horn(m, [rim(a, .04), rim(a, .17, l * .45), rim(a, .05, l)], .085, .010, .7, n=5, sides=6)
    for q in (-1, 1): horn(m, [e + V((q * .84, .10, -.74)), e + V((q * 1.20, .30, -.16)), e + V((q * 1.18, .26, .50)), e + V((q * .84, .10, 1.02))], .15, .012, .7, n=11, sides=8, flat=.8, wide=(0, 1, 0)); horn(m, [e + V((q * .74, .44, -.74)), e + V((q * .98, .74, -.46)), e + V((q * .86, .92, -.10))], .10, .012, .8, n=6, sides=7)
    # a crystal over the tip, brood sacs beside the shell
    a = middle(.10) + V((0, 0, .02)); f = m.part('crystal', 'float', a + V((0, 0, .5)), axis=(0, 0, 1), value=.05); gem(m, a + V((0, 0, .16)), a + V((0, 0, .90)), .16, 6, .4, .4, .7, .8, part=f)
    for q in range(3): horn(m, [a + polar(.10, 120 * q, -.10), a + polar(.27, 120 * q, .12), a + polar(.22, 120 * q, .44)], .062, .008, n=6, sides=6)
    for x, y, r in ((-1.30, .96, .25), (-.96, 1.34, .20), (-1.56, .54, .18), (-.58, 1.52, .14)): c = V((x, y, .12 + r * .8)); blob(m, 'sac', c, r, r * 1.3, (x * .12, y * .12, 1), (12, 7)); [horn(m, [V((x, y, .10)) + polar(r * 1.0, 90 * q + 20), V((x, y, .16 + r * .7)) + polar(r * 1.30, 90 * q + 20), V((x, y, .16 + r * 1.7)) + polar(r * .95, 90 * q + 20)], .046, .006, n=4, sides=5) for q in range(4)]
    for g in (-64, 200): p = polar(1.62, g, .14); cluster(m, p, (p.x * .2, p.y * .2, 1), .11, 4, int(g) + 99, 3.4)
    m.mark('exit', (e.x, 2.4, 0)); m.mark('smoke', (-.4, -.3, 2.0)); m.mark('smoke', (.6, -.7, 1.2)); m.mark('smoke', (-1.0, .1, 1.2)); m.mark('lamp', (e.x, 1.6, .7)); return m


def ch_factory():
    m = Grown('ch_factory', 43, 1.7); mound(m, 2.56, 10, .08, .62, .15, (4, .03), 46, .045, square=.06)
    wide = prof((-2.42, .10), (-2.10, 1.05), (-1.30, 1.90), (-.30, 2.16), (.60, 2.08), (1.30, 1.78)); tall = prof((-2.42, .30), (-2.10, 1.35), (-1.30, 2.30), (-.30, 2.70), (.60, 2.55), (1.30, 2.12))
    def way(t): a = math.radians(-3 + 67 * t); return math.cos(a), math.sin(a)
    half = Skin(lambda y, t: V((wide(y) * way(t)[0], y, .12 + tall(y) * way(t)[1])), lambda y, t: (way(t)[0], 0, way(t)[1]))
    plate(m, 'shell', half, (1.24, -2.42), (0, lambda u: 1.0 - .16 * (2 * u - 1) ** 2), (18, 8), thick=.09, inner='flesh', rim={'t1': 'bone', 's0': 'bone', 's1': 'mauve'}, lip=.055, bare='t0', turns=2, steps=(9, .035), mirror=True)
    for y0, y1 in ((.92, .10), (-.02, -.84)): plate(m, 'team', half, (y0, y1), (.30, .76), (5, 5), .075, .05, rim='mauve', lip=.030, turns=2, mirror=True)
    # ribs over the opening
    def bow(y, t, o): a = math.radians(-3 + 67 * t); return V(((wide(y) + o) * math.cos(a), y, .12 + (tall(y) + o) * math.sin(a)))
    for i, y in enumerate((.98, .02, -.94, -1.70)): limb(m, 'bone', [bow(y + .10 * t, t, .10) for t in (0, .3, .6, .9, 1.12, 1.27)], lambda s: .155 * (1 - .84 * s ** 1.8), 14, 7, .8, (0, 1, 0), mirror=True); horn(m, [bow(y + .05, .52, .14), bow(y - .02, .53, .36), bow(y - .10, .58, .56)], .08, .010, n=4, sides=6, mirror=True)
    # inside: glowing gills in a dark floor, arms with crystals
    plate(m, 'flesh', Skin(lambda y, t: V((min(1.75, wide(y) * .97) * t, y, .20)), lambda y, t: UP), (-2.2, 1.7), (0, 1), (6, 3), bare='all', mirror=True)
    for i in range(8): y = 1.02 - .40 * i; w = min(1.15, wide(y) * .62); limb(m, 'glow', [(0, y + .10, .205), (w * .5, y + .04, .205), (w, y - .10, .205)], prof((0, .075), (.7, .060), (1, .012)), 5, 5, .45, (0, 1, 0), mirror=True, caps=(False, False))
    ridge(m, 'bone', Skin(lambda y, t: V((min(1.30, wide(y) * .70) * t, y, .20)), lambda y, t: UP), [(1.15, 1), (0, 1), (-1.7, 1)], .06, 0, 10, mirror=True)
    for i, (y, z) in enumerate(((.42, 1.42), (-.50, 1.50))): a = m.part('arm', 'sway', (1.50, y, z), axis=(0, .4, 1), value=(11, -13)[i]); path = [(1.66, y, z), (1.20, y + .16, z + .22), (.74, y + .10, z), (.56, y + .02, z - .42)]; horn(m, path, .105, .02, .6, 'mauve', n=9, sides=7, part=a, mirror=True); collar(m, path, .5, .062, .06, 'bone', a, True); gem(m, (.56, y + .02, z - .34), (.54, y, z - .72), .070, 5, .7, .35, .7, .7, part=a, mirror=True); m.mark('spark', (.54, y, z - .74), a)
    # front shells that swing open beside the gate: laminated, a band of colour, teeth where they meet
    d = m.part('front shell', 'lid', (1.56, 1.26, .9), axis=(0, 0, 1), value=-104); leaf_ = Skin(lambda s, t: V((1.60 * math.cos(t * math.pi / 2), 1.24 + (.66 - .50 * s * s) * math.sin(t * math.pi / 2), .21 + (1.50 + .52 * t * t) * s)), lambda s, t: (math.cos(t * math.pi / 2), math.sin(t * math.pi / 2), .3))
    plate(m, 'shell', leaf_, (.0, 1), (.02, .985), (12, 7), thick=.08, inner='flesh', rim='bone', lip=.050, turns=2, steps=([.18, .36, .54, .80], .032), bands=[(.54, 'shell'), (.80, 'team'), (1, 'shell')], part=d, mirror=True)
    for s in (.12, .30, .48, .66, .84): p = leaf_.on(s, .97, .03); horn(m, [p, p + V((-.06, .10, .04)), p + V((-.02, .22, .12))], .055, .008, n=4, sides=6, part=d, mirror=True)
    horn(m, [(1.86, 1.52, .04), (2.14, 1.46, 1.10), (1.62, 1.36, 2.20), (.62, 1.30, 2.92), (.10, 1.24, 2.96)], .22, .02, .65, n=14, sides=9, flat=.8, wide=(0, 1, 0), mirror=True); horn(m, [(2.10, 1.50, .06), (2.44, 1.62, .55), (2.42, 1.80, 1.10), (2.18, 1.98, 1.42)], .14, .015, .8, n=7, sides=7, mirror=True)
    for x in (.0,): gem(m, (0, 1.26, 2.62), (0, 1.40, 3.0), .10, 6)
    g = petal([(0, 1.40, .185), (0, 2.0, .175), (0, 2.54, .06)], prof((0, 1.42), (.6, 1.24), (1, .55)), arch=.02); plate(m, 'flesh', g, t=(0, 1), n=(8, 6), thick=.05, rim='bone', lip=.040, bare='t0 s0', turns=2, steps=(4, .02), mirror=True)
    for a in (-38, -8): p = polar(2.34, a, .13); cluster(m, p, (p.x * .2, p.y * .2, 1), .12, 4, int(a) + 60, 3.4, mirror=True)
    m.mark('exit', (0, 3.2, 0)); m.mark('smoke', (1.2, .2, 2.3)); m.mark('smoke', (-1.3, -.8, 2.0)); m.mark('smoke', (0, -1.9, 1.6)); m.mark('lamp', (0, .6, 1.2)); m.mark('lamp', (0, 2.2, 1.0)); return m


def ch_airpad():
    m = Grown('ch_airpad', 44, 1.7); mound(m, 2.34, 4, .20, .45, .16, (4, .032), 44, .045, phase=90)
    # thick stem with roots
    rings(m, 'flesh', [(1.20, .10), (.92, .32), (.84, .60), (1.00, .86), (1.34, 1.00)], 28); first = m.count(); limb(m, 'shell', [polar(.98, 22.5, .98), polar(.90, 22.5, .60), polar(1.20, 22.5, .28), polar(1.86, 22.5, .06)], prof((0, .16), (.5, .19), (1, .03)), 8, 7, .8, polar(1, 112.5), mirror=True); last = m.count()
    for a in (45, -45, -90): copy(m, first, last, a)
    # platform: bone rim, plates, rings of light
    rings(m, 'bone', [(1.34, .96), (1.47, 1.02), (1.49, 1.10), (1.42, 1.15), (1.34, 1.125)], 36, smooth=80); first = m.count(); f = round_(1., 1.12); plate(m, 'mauve', f, (.99, 1.355), (-.11, .11), (3, 3), thick=.05, lip=.020, bare='s0', turns=2, mirror=True); last = m.count()
    for a in (22.5, 45, 67.5, -22.5, -45, -67.5): copy(m, first, last, a)
    for a in (90, -90): copy(m, first, last, a, True)
    rings(m, 'glow', [(1.36, 1.09), (.90, 1.10)], 32); rings(m, 'bone', [(.93, 1.10), (.91, 1.145), (.85, 1.145), (.83, 1.10)], 32, smooth=60)
    first = m.count(); plate(m, 'team', f, (.42, .62), (-.225, .225), (3, 4), thick=.05, lip=.020, turns=2, mirror=True); plate(m, 'shell', f, (.64, .81), (-.235, .235), (3, 4), thick=.05, lip=.020, turns=2, mirror=True); last = m.count(); copy(m, first, last, 45); copy(m, first, last, -45); copy(m, first, last, 90, True); copy(m, first, last, -90, True)
    rings(m, 'flesh', [(.86, 1.105), (.05, 1.105)], 28); rings(m, 'bone', [(.36, 1.10), (.34, 1.15), (.27, 1.15), (.26, 1.10)], 20, smooth=60); disc(m, 'glow', .27, (0, 0, 1.12), 18, lift=.01)
    # four great petals: dark, laminated, a light seam, a band of colour, bone tips and thorns along the rim
    def make(part):
        f = petal([(1.36, 0, 1.00), (2.02, 0, 1.12), (2.74, 0, 1.52), (3.16, 0, 2.30)], prof((0, .52), (.40, 1.02), (.70, .86), (.90, .44), (1, .012)), lambda s: (-.2 - .9 * s, 0, 1), -.16, .05)
        leaf(m, f, .11, .48, (20, 4), .08, .050, 'mauve', steps=([.16, .32, .48, .64, .80], .035), bands=[(.48, 'shell'), (.80, 'team'), (1, 'bone')], part=part, mirror=True)
        for q in (-1, 1): ridge(m, 'bone', f, [(.03, .40 * q), (.3, .54 * q), (.58, .50 * q)], lambda g: .055 * (1 - .45 * g), .03, 10, part=part, mirror=True)
        for q in (-1, 1): [horn(m, [f.at(s, q * .96), f.at(s + .03, q * 1.10) + V((0, 0, .08)), f.at(s + .10, q * 1.12) + V((0, 0, .28))], .075, .010, n=4, sides=6, part=part, mirror=True) for s in (.28, .46)]
    whorl(m, make, [(45, False), (-45, False)], 'petal', 'lid', (1.40, 0, 1.02), value=26)
    for a in (0, 90, -90):
        first = m.count(); horn(m, [polar(1.42, 0, 1.0), polar(1.78, 0, 1.12), polar(1.92, 0, 1.44)], .085, .012, n=6, sides=7, mirror=True); gem(m, polar(1.60, 0, 1.08), polar(1.70, 0, 1.36), .06, 5, mirror=True); place(m, first, Matrix.Rotation(math.radians(a), 4, 'Z'))
        for s in m.solids[first:]: s['half'] = a == 0
    m.mark('pad', (0, 0, 1.14)); m.mark('smoke', (1.0, .4, 1.1)); m.mark('smoke', (-.9, -.7, 1.1)); m.mark('lamp', (0, 0, 1.6)); return m


def ch_radar():
    m = Grown('ch_radar', 45, 1.7); mound(m, 1.57, 6, .12, .42, .16, (4, .03), 38, .04)
    # foot: leaves of shell that lie on the ground, roots between them
    first = m.count(); plate(m, 'shell', petal([(.50, 0, .60), (.86, 0, .60), (1.22, 0, .40), (1.50, 0, .12)], prof((0, .22), (.40, .42), (.75, .25), (1, .008)), lambda s: (.4 + .5 * s, 0, 1), .26, .16), n=(10, 5), thick=.05, lip=.030, turns=2, bare='s0', rim='mauve', steps=([.22, .40, .57, .74], .028), bands=[(.22, 'mauve'), (.74, 'shell'), (1, 'bone')]); last = m.count(); place(m, first, Matrix.Rotation(math.radians(30), 4, 'Z'))
    for a in range(60, 360, 60): copy(m, first, last, a)
    for a in (-60, 0, 60): talon(m, .60, 1.54, .13, a, .36)
    # neck: a thick stalk in overlapping layers that bends back and carries the head
    rings(m, 'flesh', [(.96, .12), (.80, .38), (.62, .62), (.52, .80)], 22); path = [(0, .03, .30), (0, .02, .62), (0, -.24, 1.04), (0, -.40, 1.58), (0, -.12, 2.16)]; r = prof((0, .62), (.22, .52), (.45, .40), (.75, .34), (1, .38)); limb(m, 'flesh', path, lambda s: r(s) * .86, 12, 9, wide=(1, 0, 0))
    for i in range(6):
        a, e = i / 6, (i + 1) / 6 + .025; k = r((a + e) / 2); limb(m, 'shell' if i % 2 else 'mauve', [spline(path, mix(a, e, q)) for q in (0, .5, 1)], prof((0, k * 1.28), (.5, k * 1.12), (1, k * .94)), 3, 12, .94, (1, 0, 0), caps=(False, False)); p = spline(path, (a + e) / 2) + V((0, -k * .95, .02)); horn(m, [p, p + V((0, -.18, .05)), p + V((0, -.32, .26))], .095 - .004 * i, .008, n=4, sides=6)
        p = spline(path, a + .06); horn(m, [p + V((k * .95, .02, 0)), p + V((k * .95 + .22, .05, .05)), p + V((k * .95 + .31, .10, .28))], .080, .008, n=5, sides=6, mirror=True) if i in (1, 3) else None
    # head: one great folded ear that listens to the sky, a rib with a crystal on every fold
    lean = 42; base = V((0, -.10, 2.22)); out = V((0, math.cos(math.radians(lean)), math.sin(math.radians(lean)))); eye = base + out * .74
    way = scallop(m, base, lean, 106, .16, .96, 4, 'mauve', 'shell', 0., .10, .05, .032, 20); scallop(m, base - out * .045, lean, 106, .74, 1.44, 4, 'team', 'shell', 0., .10, .05, .040, 20)
    for i, l in enumerate((2.10, 2.02, 1.84, 1.58, 1.52)): d = way(i / 4); back = out * -.09; horn(m, [base + d * .20 + back, base + d * .80 + back, base + d * 1.46 + back * .3, base + d * l + out * .26], .105, .012, .7, n=10, sides=7, mirror=i > 0); gem(m, base + d * 1.06 + out * .04, base + d * 1.56 + out * .12, .078, 5, .8, .4, .7, .7, mirror=i > 0, seed=i)
    lathe(m, 'flesh', [(.26, -.30), (.50, -.08), (.48, .08), (.32, .20), (.16, .23)], base, rot=(lean - 90, 0, 0), sides=16)
    # crystal eye in the middle of the ear, held by three horns, two rings around it
    horn(m, [base + V((.18, .16, -.14)), eye + V((.55, -.12, -.44)), eye + V((.62, .16, .08))], .105, .012, n=8, sides=7, mirror=True); horn(m, [base + V((0, .24, -.20)), eye + V((0, .14, -.66)), eye + V((0, .55, -.38))], .105, .012, n=8, sides=7)
    o = m.part('eye', 'float', eye, axis=(0, 0, 1), value=.035); orb(m, eye, .40, o)
    for i, (R, tilt, v) in enumerate(((.70, 24, .20), (.90, -34, -.13))): n = Matrix.Rotation(math.radians(tilt), 3, 'Y') @ Matrix.Rotation(math.radians(12), 3, 'X') @ UP; q = m.part('ring', 'spin', eye, axis=(0, 0, 1), value=v); hoop(m, ('bone', 'mauve')[i], eye, n, R, (.050, .046)[i], n=28, sides=6, flat=1.5, part=q); u = n.orthogonal().normalized(); [gem(m, eye + u * R * z - n * .13, eye + u * R * z + n * .21, .085, 5, part=q, seed=i) for z in (-1, 1)]
    for a in (30, -30): p = polar(1.44, a - 14, .10); cluster(m, p, (p.x * .25, p.y * .25, 1), .10, 3, int(a) + 70, 3.0, mirror=True)
    m.mark('smoke', (0, -.4, 1.6)); m.mark('smoke', (.3, 0, .8)); m.mark('lamp', (0, .7, 2.8)); return m


def ch_lab():
    m = Grown('ch_lab', 46, 1.7); mound(m, 2.07, 6, .12, .50, .16, (4, .032), 42, .045)
    # three towers whose points meet over the crystal: two make a pointed arch, the third closes it behind
    first = m.count(); k = claw(m, [(1.46, 0, .05), (1.78, 0, .90), (1.70, 0, 1.85), (1.26, 0, 2.74), (.66, 0, 3.38), (.08, 0, 3.74)], prof((0, .60), (.22, .64), (.5, .50), (.76, .29), (.92, .11), (1, .02)), (1, 0, .5), lambda s: .52 + .45 * s * s, .16, (18, 7), (9, .035), ((.12, 'shell'), (.67, 'team'), (.78, 'mauve'), (1, 'bone')), .06, .042, layers=9, mirror=True)
    thorns(m, k, [(.14, 0), (.26, 0), (.38, 0)], prof((0, .34), (1, .24)), .080, (0, 0, .9), mirror=True)
    for q in (-1, 1):
        f = petal([polar(1.52, q * 20, .05), polar(1.82, q * 21, .62), polar(1.74, q * 21, 1.26), polar(1.48, q * 20, 1.86)], prof((0, .26), (.35, .33), (.75, .19), (1, .008)), polar(1, q * 24, .3), .45, .12); plate(m, 'mauve', f, n=(9, 4), thick=.045, inner='flesh', rim='bone', lip=.028, turns=2, bare='s0', steps=([.34, .66], .022), mirror=True)
        for s, r in ((.20, .055), (.38, .048), (.54, .040)): pore(m, f, s, 0, r, 'flesh', 'glow', 1.9, 9, mirror=True, off=.03)
    horn(m, [(1.60, 0, .36), (1.86, 0, .32), (2.08, 0, .0)], .15, .02, .6, n=5, sides=7, mirror=True); place(m, first, Matrix.Rotation(math.radians(-6), 4, 'Z')); last = m.count(); copy(m, first, last, -84, True)
    lathe(m, 'bone', [(.10, 3.56), (.19, 3.64), (.17, 3.74), (.08, 3.80)], sides=12, smooth=80); gem(m, (0, 0, 3.66), (0, 0, 4.08), .11, 6)
    # drum with ribs, light in its bowl, a hall at the front
    rings(m, 'flesh', [(1.36, .10), (1.24, .62), (1.04, .94), (.78, 1.04)], 24); rings(m, 'bone', [(.80, 1.00), (.82, 1.10), (.72, 1.15), (.62, 1.08)], 24, smooth=80); rings(m, 'flesh', [(.64, 1.10), (.52, .92), (.48, .88)], 24); disc(m, 'glow', .50, (0, 0, .90), 20, lift=.04)
    first = m.count(); horn(m, [polar(.76, 15, 1.10), polar(1.06, 15, 1.02), polar(1.29, 15, .66), polar(1.44, 15, .08)], .075, .035, .5, 'shell', n=7, sides=6, mirror=True); last = m.count()
    for a in (30, 45, 60, -30, -60, -75, -90): copy(m, first, last, a)
    o = petal([(0, 1.86, .10), (0, 1.62, .55), (0, 1.24, .98)], prof((0, .40), (.45, .46), (1, .10)), (0, 1, .5), .14); plate(m, 'glow', o, (.0, .9), (-.9, .9), (5, 4), -.06, bare='all'); edge = [o.on(q, -1.04, .02) for q in (0, .3, .6, .85, 1)] + [o.on(1, 0, .02)]; limb(m, 'bone', edge, prof((0, .11), (1, .05)), 10, 7, caps=(False, False), mirror=True); horn(m, [(.44, 1.92, .04), (.66, 1.90, .50), (.56, 1.78, 1.02), (.30, 1.66, 1.30)], .11, .012, n=8, sides=7, mirror=True)
    t = petal([(0, 1.66, .24), (0, 1.90, .18), (0, 2.08, .05)], prof((0, .40), (.6, .38), (1, .16)), arch=.05); plate(m, 'flesh', t, t=(0, 1), n=(4, 4), thick=.05, rim='bone', lip=.03, bare='t0 s0', turns=2, mirror=True)
    # crystal and the ring around it
    c = m.part('crystal', 'float', (0, 0, 2.1), axis=(0, 0, 1), value=.10); gem(m, (0, 0, 1.26), (0, 0, 3.16), .40, 7, .22, .42, .68, .80, part=c)
    r = m.part('ring', 'spin', (0, 0, 1.95), axis=(0, 0, 1), value=.08); n = Matrix.Rotation(math.radians(14), 3, 'X') @ UP; first = m.count(); hoop(m, 'bone', (0, 0, 1.95), n, .76, .050, (8, 82), 8, 6, 1.5, part=r); hoop(m, 'mauve', (0, 0, 1.95), n, .76, .070, (-9, 9), 2, 7, 1.5, part=r)
    for a in (90, 180, 270):
        turn = Matrix.Translation((0, 0, 1.95)) @ Matrix.Rotation(math.radians(a), 4, n) @ Matrix.Translation((0, 0, -1.95))
        for i in (first, first + 1): s = m.solids[i]; me = s['mesh'].copy(); me.transform(turn); m.solids.append({**s, 'mesh': me, 'twin': i})
    m.mark('exit', (0, 2.6, 0)); m.mark('smoke', (1.0, .5, 1.6)); m.mark('smoke', (-.9, .4, 2.2)); m.mark('smoke', (0, -1.0, 2.0)); m.mark('lamp', (0, 1.9, .8)); m.mark('lamp', (0, 0, 1.8)); return m


MODELS = {
    'ch_tank': (ch_tank, 768), 'ch_worker': (ch_worker, 768), 'ch_mirage': (ch_mirage, 512), 'ch_aa': (ch_aa, 768), 'ch_tesla': (ch_tesla, 768), 'ch_shield': (ch_shield, 768), 'ch_artillery': (ch_artillery, 768), 'ch_lance': (ch_lance, 768),
    'ch_drone': (ch_drone, 512), 'ch_gunship': (ch_gunship, 768),
    'ch_hq': (ch_hq, 1024), 'ch_power': (ch_power, 1024), 'ch_refinery': (ch_refinery, 1024), 'ch_barracks': (ch_barracks, 1024), 'ch_factory': (ch_factory, 1024), 'ch_airpad': (ch_airpad, 1024), 'ch_radar': (ch_radar, 1024), 'ch_lab': (ch_lab, 1024),
    'ch_turret': (ch_turret, 768), 'ch_aaturret': (ch_aaturret, 768), 'ch_coil': (ch_coil, 768), 'ch_prism': (ch_prism, 768),
}

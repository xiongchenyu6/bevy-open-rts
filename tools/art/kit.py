"""Hard-surface modelling kit for units and buildings (runs inside Blender).

A model is a set of solids. Every solid has a material and belongs to a part; the game moves the parts (turret, gun, wheel ...).
Metres, x right, y forward, z up. Solids that sit on one side are given once with mirror=True; solids on the middle line are cut in
half and mirrored by themselves, so both halves share their piece of the texture.

`Model.finish` unwraps, bakes paint, wear, dirt and shade into two pictures and returns plain arrays:
  colour picture:  rgb paint, alpha team colour mask
  surface picture: r roughness, g metal, b glow, alpha light that reaches the point
"""
import math, os, random, sys
import bpy, bmesh, numpy as np
from mathutils import Euler, Matrix, Vector

V = Vector

# What the game does with a part. Every kind turns about or slides along `axis` at `pivot`; children follow their parent.
KINDS = [
    'body',     # stays
    'turret',   # turns to the target; axis z
    'gun',      # child of a turret (or of the body): lifts to the target about x and recoils along the barrel by `value` metres
    'wheel',    # rolls with the ground speed of its side; axis x, value = radius
    'steer',    # the same, and turns into curves
    'track',    # a belt that runs with the ground speed; made by tracks()
    'spin',     # turns all the time while the thing works or flies; value = turns per second (rotors, dishes, gears)
    'leg',      # thigh: swings with the gait about x; value = phase 0..1
    'shin',     # child of a leg: bends at the knee while the leg is lifted; same value
    'foot',     # child of a shin: stays level; same value
    'sway',     # swings to and fro about axis by `value` degrees while working or moving (jaws, petals, arms, wings)
    'pump',     # slides to and fro along axis by `value` metres while working (pistons, hammers)
    'float',    # hovers up and down by `value` metres and turns slowly about axis (crystals)
    'door',     # slides along axis by `value` metres when something comes out
    'lid',      # turns about axis by `value` degrees when something comes out
]

def srgb(text):
    c = [int(text[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return tuple(x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4 for x in c)


class Model:
    def __init__(self, name, palette, seed=1):
        self.name, self.palette, self.random = name, palette, random.Random(seed)
        self.parts = [dict(name='body', kind='body', parent=-1, pivot=(0, 0, 0), axis=(0, 0, 1), value=0.)]
        self.solids, self.marks, self.names = [], [], list(palette)
        bpy.ops.wm.read_factory_settings(use_empty=True)

    # ---- structure
    def part(self, name, kind, pivot, parent=0, axis=(0, 0, 1), value=0.):
        assert kind in KINDS, kind
        self.parts.append(dict(name=name, kind=kind, parent=parent, pivot=tuple(pivot), axis=tuple(axis), value=value))
        return len(self.parts) - 1

    def mark(self, kind, at, part=0, aim=(0, 1, 0), size=0.):
        """A point the game uses: muzzle (one per barrel, in firing order), exhaust, chimney (always smokes while working), smoke (where damage smokes, one to
        three), lamp (light on the ground), dock (where a harvester unloads), exit (where units appear), pad (where aircraft stand), spark (welding)."""
        assert kind in ('muzzle', 'exhaust', 'chimney', 'smoke', 'lamp', 'dock', 'exit', 'pad', 'spark'), kind
        self.marks.append(dict(kind=kind, at=tuple(at), part=part, aim=tuple(aim), size=size))

    # ---- solids
    def mesh(self, material, verts, faces, part=0, bevel=0., segments=1, mirror=False, at=(0, 0, 0), rot=(0, 0, 0), smooth=35, sym=None, scale=(1, 1, 1), subdivide=0, flag=0):
        me = bpy.data.meshes.new('s'); me.from_pydata([tuple(v) for v in verts], [], faces); me.validate()
        o = bpy.data.objects.new('s', me); bpy.context.collection.objects.link(o)
        place = Matrix.Translation(V(at)) @ Euler([math.radians(a) for a in rot]).to_matrix().to_4x4() @ Matrix.Diagonal(V(scale).to_4d())
        bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.recalc_face_normals(bm, faces=bm.faces); bm.to_mesh(me); bm.free()
        me.transform(place)
        if subdivide:
            m = o.modifiers.new('u', 'SUBSURF'); m.levels = m.render_levels = subdivide
        if bevel:
            m = o.modifiers.new('b', 'BEVEL'); m.width = bevel; m.segments = segments; m.limit_method = 'ANGLE'; m.angle_limit = math.radians(28)
            m.use_clamp_overlap = True
        bpy.context.view_layer.update()
        got = bpy.data.meshes.new_from_object(o.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        bpy.data.objects.remove(o)
        x = [v.co.x for v in got.vertices]
        middle = not mirror and (sym if sym is not None else abs(min(x) + max(x)) < 1e-3 and max(x) > 1e-3)
        bm = bmesh.new(); bm.from_mesh(got)
        if middle:
            bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, 0), plane_no=(-1, 0, 0), clear_outer=True, dist=1e-5)
        bmesh.ops.triangulate(bm, faces=bm.faces, quad_method='BEAUTY', ngon_method='BEAUTY')
        bm.to_mesh(got); bm.free()
        self.solids.append(dict(mesh=got, material=self.names.index(material), part=part, half=middle or mirror, middle=middle, smooth=smooth, flag=flag, twin=None))
        return self

    def count(self):
        return len(self.solids)

    def repeat(self, first, at=(0, 0, 0), part=None, rot=(0, 0, 0), about=(0, 0, 0), last=None, turns=None):
        """Copies the solids made since `first` (from count()): turned by rot about a point, then moved by at. `turns`: one copy per angle about z.
        Copies share the texture of the original. For several copies in a loop keep last=count() from before the loop, or copies are copied again."""
        last = last or len(self.solids)
        if turns:
            for a in turns: self.repeat(first, at, part, (0, 0, a), about, last)
            return self
        turn = Matrix.Translation(V(at) + V(about)) @ Euler([math.radians(a) for a in rot]).to_matrix().to_4x4() @ Matrix.Translation(-V(about))
        for i in range(first, last):
            s = self.solids[i]; assert not s['middle'] or (abs(at[0]) < 1e-6 and not rot[1] and rot[2] % 180 == 0), 'a piece on the middle line can only move along it; build it with sym=False'
            me = s['mesh'].copy(); me.transform(turn); self.solids.append({**s, 'mesh': me, 'part': s['part'] if part is None else part, 'twin': i if s['twin'] is None else s['twin']})
        return self

    def hull(self, material, points, **k):
        """Convex hull of points."""
        bm = bmesh.new()
        for p in points: bm.verts.new(p)
        r = bmesh.ops.convex_hull(bm, input=bm.verts)
        bmesh.ops.delete(bm, geom=[g for g in r['geom_interior'] if isinstance(g, bmesh.types.BMVert)], context='VERTS')
        bmesh.ops.dissolve_limit(bm, angle_limit=math.radians(1), verts=bm.verts, edges=bm.edges)
        bm.verts.index_update()
        data = [v.co.copy() for v in bm.verts], [[v.index for v in f.verts] for f in bm.faces]; bm.free()
        return self.mesh(material, *data, **k)

    def prism(self, material, profile, half, taper=0., x=0., **k):
        """A side view (y, z) drawn out over the width; taper draws the upper points in."""
        low = min(p[1] for p in profile); high = max(p[1] for p in profile)
        w = lambda z: half - taper * (z - low) / max(high - low, 1e-6)
        n = len(profile); verts = [(x - w(z), y, z) for y, z in profile] + [(x + w(z), y, z) for y, z in profile]
        return self.mesh(material, verts, [list(range(n)), list(range(2 * n - 1, n - 1, -1))] + [[i, i + n, (i + 1) % n + n, (i + 1) % n] for i in range(n)], **k)

    def plate(self, material, outline, z0, z1, taper=0., **k):
        """A plan (x, y) drawn up from z0 to z1; taper draws the top in."""
        c = V((sum(p[0] for p in outline) / len(outline), sum(p[1] for p in outline) / len(outline)))
        def top(p):
            d = V(p) - c; return c + d * max(0, 1 - taper / max(d.length, 1e-6))
        n = len(outline); verts = [(*p, z0) for p in outline] + [(*top(p), z1) for p in outline]
        return self.mesh(material, verts, [list(range(n))[::-1], list(range(n, 2 * n))] + [[i, (i + 1) % n, (i + 1) % n + n, i + n] for i in range(n)], **k)

    def box(self, material, size, at=(0, 0, 0), taper=(0, 0), **k):
        """at is the centre; taper draws the top in along x and y."""
        x, y, z = (s / 2 for s in size); tx, ty = taper
        verts = [(sx * (x - (tx if sz > 0 else 0)), sy * (y - (ty if sz > 0 else 0)), sz * z) for sz in (-1, 1) for sy in (-1, 1) for sx in (-1, 1)]
        return self.mesh(material, verts, [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]], at=at, **k)

    def lathe(self, material, profile, at=(0, 0, 0), axis='z', sides=16, arc=360, **k):
        """(radius, height) points turned around an axis."""
        full = arc >= 360; n = sides if full else sides + 1; rows = []
        verts = []
        for r, h in profile:
            row = []
            if r < 1e-6:
                verts.append((0, 0, h)); row = [len(verts) - 1] * n
            else:
                for i in range(n):
                    a = math.radians(arc) * i / sides + (math.pi / sides if full else 0)
                    verts.append((r * math.cos(a), r * math.sin(a), h)); row.append(len(verts) - 1)
            rows.append(row)
        faces = []
        for a, b in zip(rows, rows[1:]):
            for i in range(sides if full else sides):
                j = (i + 1) % n; f = [a[i], a[j], b[j], b[i]]; f = [v for q, v in enumerate(f) if v not in f[:q]]
                if len(f) > 2: faces.append(f)
        for row, flip in ((rows[0], True), (rows[-1], False)):
            if len(set(row)) > 2 and full: faces.append(row[::-1] if flip else row)
        turn = {'z': (0, 0, 0), 'y': (-90, 0, 0), 'x': (0, 90, 0)}[axis] if isinstance(axis, str) else axis
        rot = k.pop('rot', None)
        if rot: verts = [Euler([math.radians(a) for a in turn]).to_matrix() @ V(v) for v in verts]; turn = rot
        return self.mesh(material, verts, faces, at=at, rot=turn, **k)

    def cyl(self, material, r, length, at=(0, 0, 0), axis='z', r2=None, sides=14, bevel=0., **k):
        """at is the start of the cylinder."""
        r2 = r if r2 is None else r2
        if bevel:
            b = min(bevel, length / 3, r / 2, r2 / 2); profile = [(r - b, 0), (r, b), (r2, length - b), (r2 - b, length)]
        else: profile = [(r, 0), (r2, length)]
        return self.lathe(material, profile, at=at, axis=axis, sides=sides, **k)

    def tube(self, material, path, radius, sides=8, **k):
        """A pipe through points; radius may be a list."""
        path = [V(p) for p in path]; radii = radius if isinstance(radius, (list, tuple)) else [radius] * len(path)
        verts, rows, up = [], [], None
        for i, p in enumerate(path):
            d = ((path[min(i + 1, len(path) - 1)] - p).normalized() + (p - path[max(i - 1, 0)]).normalized()).normalized()
            if up is None: up = d.orthogonal().normalized()
            u = (up - d * up.dot(d)).normalized(); up = u; w = d.cross(u); rows.append(range(len(verts), len(verts) + sides))
            verts += [p + (u * math.cos(2 * math.pi * s / sides) + w * math.sin(2 * math.pi * s / sides)) * max(radii[i], 1e-4) for s in range(sides)]
        faces = [[a[s], a[(s + 1) % sides], b[(s + 1) % sides], b[s]] for a, b in zip(rows, rows[1:]) for s in range(sides)]
        return self.mesh(material, verts, faces + [list(rows[0])[::-1], list(rows[-1])], **k)

    def loft(self, material, rings, cap=True, **k):
        """A skin over rings of equally many points (shells, hulls, petals); use smooth=80 and subdivide=1 for soft forms."""
        n = len(rings[0]); verts = [p for ring in rings for p in ring]
        faces = [[a * n + i, a * n + (i + 1) % n, (a + 1) * n + (i + 1) % n, (a + 1) * n + i] for a in range(len(rings) - 1) for i in range(n)]
        if cap: faces += [list(range(n))[::-1], list(range(len(verts) - n, len(verts)))]
        return self.mesh(material, verts, faces, **k)

    def horn(self, material, at, to, bend=(0, 0, 0), r=.1, tip=.004, sides=8, steps=6, power=1., flat=1., **k):
        """A curved horn or claw from `at` to `to`, bowed by `bend`; flat < 1 presses it into a blade."""
        a, b, c = V(at), V(to), V(bend); t = [i / steps for i in range(steps + 1)]
        path = [a.lerp(b, q) + c * 4 * q * (1 - q) for q in t]; radii = [tip + (r - tip) * (1 - q) ** power for q in t]
        k.setdefault('smooth', 60)
        if flat == 1.: return self.tube(material, path, radii, sides=sides, **k)
        out = c.normalized() if c.length > 1e-6 else (b - a).orthogonal().normalized(); rings = []
        for i, p in enumerate(path):
            d = (path[min(i + 1, steps)] - path[max(i - 1, 0)]).normalized(); u = (out - d * out.dot(d)).normalized(); w = d.cross(u)
            rings.append([p + u * math.cos(2 * math.pi * s / sides) * radii[i] + w * math.sin(2 * math.pi * s / sides) * radii[i] * flat for s in range(sides)])
        return self.loft(material, rings, **k)

    def crystal(self, material, at, to, r=.1, sides=6, neck=.55, wide=.35, **k):
        """A faceted crystal standing from `at` to `to`."""
        a, b = V(at), V(to); d = b - a; u = d.orthogonal().normalized(); w = d.normalized().cross(u); ring = lambda q, s, turn=0: [a + d * q + (u * math.cos(2 * math.pi * (i + turn) / sides) + w * math.sin(2 * math.pi * (i + turn) / sides)) * r * s for i in range(sides)]
        verts = ring(0, neck) + ring(wide, 1) + ring(.72, .82) + [b]; n = sides; faces = [list(range(n))[::-1]]
        for q in (0, 1): faces += [[q * n + i, q * n + (i + 1) % n, (q + 1) * n + (i + 1) % n, (q + 1) * n + i] for i in range(n)]
        k.setdefault('smooth', 5); return self.mesh(material, verts, faces + [[2 * n + i, 2 * n + (i + 1) % n, 3 * n] for i in range(n)], **k)

    def bolts(self, material, points, r=.018, up=(0, 0, 1), **k):
        up = V(up).normalized(); u = up.orthogonal().normalized(); w = up.cross(u)
        for p in points:
            ring = [V(p) + (u * math.cos(a * math.pi / 3) + w * math.sin(a * math.pi / 3)) * r for a in range(6)]
            self.mesh(material, ring + [q + up * r * .7 - (q - V(p)) * .25 for q in ring], [list(range(5, -1, -1)), list(range(6, 12))] + [[i, (i + 1) % 6, (i + 1) % 6 + 6, i + 6] for i in range(6)], **k)
        return self

    def slats(self, material, size, at, count, frame=None, **k):
        """A grille: `count` bars across y inside a dark box."""
        x, y, z = size
        self.box(frame or material, (x, y, z * .4), V(at) - V((0, 0, z * .3)), **k)
        for i in range(count):
            self.box(material, (x * .92, y / count * .5, z), V(at) + V((0, (i + .5) * y / count - y / 2, 0)), **k)
        return self

    def tracks(self, x, width, wheels, r, top=None, idler=None, belt=.045, spokes='metal', part_of=0, thick=None):
        """Running gear on both sides: wheels at (y, z) with radius r, sprocket and idler at both ends of `idler` [(y, z, r), (y, z, r)]."""
        gear = [(y, z, r) for y, z in wheels]; ends = idler or []
        first = self.count()
        for i, (y, z, q) in enumerate(gear + ends):
            w = self.part('wheel', 'wheel', (x, y, z), part_of, (1, 0, 0), q)
            if i and abs(q - r) < r * .35:
                self.repeat(first, (0, y - gear[0][0], z - gear[0][1]), w, last=once); continue
            self.lathe('rubber', [(q * .62, -width * .42), (q * .97, -width * .42), (q, -width * .36), (q, width * .36), (q * .97, width * .42), (q * .62, width * .42)], at=(x, y, z), axis='x', sides=12, part=w, mirror=True)
            self.lathe(spokes, [(0, width * .30), (q * .30, width * .46), (q * .34, width * .36), (q * .64, width * .40), (q * .64, -width * .40), (0, -width * .4)], at=(x, y, z), axis='x', sides=10, part=w, mirror=True)
            for a in range(3):
                c, s = math.cos(a * 2.094), math.sin(a * 2.094)
                self.box('dark', (width * .1, q * .18, q * .18), (x + width * .42, y + c * q * .47, z + s * q * .47), part=w, mirror=True)
            once = self.count()
        # the belt runs around the outer circles
        circles = sorted([(y, z, q + belt) for y, z, q in gear + ends]); path = []
        pts = [V((0, y + math.cos(a) * q, z + math.sin(a) * q)) for y, z, q in circles for a in np.linspace(0, 2 * math.pi, 28, endpoint=False)]
        bm = bmesh.new()
        flat = [bm.verts.new((p.y, p.z, 0)) for p in pts]
        from mathutils.geometry import convex_hull_2d
        order = convex_hull_2d([(p.y, p.z) for p in pts]); bm.free()
        ring = [pts[i] for i in order]
        if top is not None: ring = [V((0, p.y, min(p.z, top))) for p in ring]
        n = len(ring); inner = []
        c = sum(ring, V()) / n
        for i, p in enumerate(ring):
            t = (ring[(i + 1) % n] - ring[i - 1]).normalized(); normal = V((0, t.z, -t.y))
            if normal.dot(p - c) < 0: normal = -normal
            inner.append(p - normal * belt)
        h = width / 2; verts = [p + V((x + s * h, 0, 0)) for s in (-1, 1) for p in ring] + [p + V((x + s * h, 0, 0)) for s in (-1, 1) for p in inner]
        faces = []
        for i in range(n):
            j = (i + 1) % n
            faces += [[i, j, n + j, n + i], [2 * n + i, 3 * n + i, 3 * n + j, 2 * n + j], [i, 2 * n + i, 2 * n + j, j], [n + i, n + j, 3 * n + j, 3 * n + i]]
        t = self.part('track', 'track', (x, 0, 0), part_of, (1, 0, 0), sum((ring[(i + 1) % n] - ring[i]).length for i in range(n)))
        self.mesh('track', verts, faces, part=t, mirror=True, flag=1)
        # way along the belt, counted so that the lower side runs backwards when the vehicle drives forwards
        way = np.array([0.] + [(ring[(i + 1) % n] - ring[i]).length for i in range(n)]).cumsum(); area = sum(ring[i].y * ring[(i + 1) % n].z - ring[(i + 1) % n].y * ring[i].z for i in range(n))
        self.solids[-1]['belt'] = way[-1] - way if area > 0 else way
        self.belt = getattr(self, 'belt', {}); self.belt[t] = ring

    # ---- finish
    def finish(self, size=512, density=None, samples=16, dirt=.6, ground=.5):
        """Joins, unwraps and bakes. Returns (arrays, colour picture, surface picture)."""
        verts, faces, mats, part, flags, half, normals, belts, base, spans, twins = [], [], [], [], [], [], [], [], 0, [], []
        for q in self.solids:
            me, material, p, mirrored, smooth, flag = (q[k] for k in ('mesh', 'material', 'part', 'half', 'smooth', 'flag')); spans.append((sum(map(len, faces)), len(me.polygons))); twins.append(q['twin'])
            n = len(me.vertices); co = np.empty(n * 3); me.vertices.foreach_get('co', co)
            tri = np.array([list(f.vertices) for f in me.polygons]).reshape(-1, 3)
            verts.append(co.reshape(-1, 3)); faces.append(tri + base); base += n
            mats += [material] * len(tri); part += [p] * len(tri); flags += [flag] * len(tri); half += [mirrored] * len(tri)
            normals.append(corner_normals(co.reshape(-1, 3), tri, smooth)); belt = np.zeros((len(tri), 3, 2))
            if q.get('belt') is not None:
                m = len(q['belt']) - 1; i = tri % m; i = np.where((i == 0) & (i.max(1, keepdims=True) == m - 1), m, i); belt = np.stack([q['belt'][i], np.where(tri // m % 2, 1., -1.)], -1)
            belts.append(belt.reshape(-1, 2))
        verts, faces, normals, belts = np.vstack(verts), np.vstack(faces), np.vstack(normals), np.vstack(belts)
        mats, part, flags, half = map(np.array, (mats, part, flags, half))
        me = bpy.data.meshes.new(self.name); me.from_pydata(verts.tolist(), [], faces.tolist())
        me.polygons.foreach_set('material_index', mats); me.polygons.foreach_set('use_smooth', [True] * len(faces))
        me.normals_split_custom_set(normals.tolist())
        o = bpy.data.objects.new(self.name, me); bpy.context.collection.objects.link(o)
        self.shade(me, dirt, ground, verts[:, 2].max())
        bpy.context.view_layer.objects.active = o; o.select_set(True)
        own = np.ones(len(faces), bool)
        for (start, n), twin in zip(spans, twins): own[start:start + n] = twin is None
        bpy.context.tool_settings.mesh_select_mode = (False, False, True); bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='DESELECT'); bpy.ops.object.mode_set(mode='OBJECT')
        me.polygons.foreach_set('select', own); bpy.ops.object.mode_set(mode='EDIT')
        bpy.ops.uv.smart_project(angle_limit=math.radians(58), island_margin=0, area_weight=0, correct_aspect=True, scale_to_bounds=False)
        bpy.ops.uv.select_all(action='SELECT'); bpy.ops.uv.average_islands_scale()
        bpy.ops.uv.pack_islands(rotate=True, margin_method='FRACTION', margin=2.2 / size)
        bpy.ops.object.mode_set(mode='OBJECT')
        uv = np.empty(len(faces) * 6); me.uv_layers.active.data.foreach_get('uv', uv); uv = uv.reshape(-1, 3, 2)
        uv[~own] = 9.; me.uv_layers.active.data.foreach_set('uv', uv.reshape(-1))  # copies stay out of the picture
        # what the other half keeps from the light
        keep = np.where(half)[0]
        if len(keep):
            other = bpy.data.meshes.new('other'); used, index = np.unique(faces[keep], return_inverse=True)
            other.from_pydata((verts[used] * [-1, 1, 1]).tolist(), [], index.reshape(-1, 3)[:, ::-1].tolist())
            bpy.context.collection.objects.link(bpy.data.objects.new('other', other))
        colour, surface = self.bake(o, size, samples)
        for (start, n), twin in zip(spans, twins):
            if twin is not None: uv[start:start + n] = uv[spans[twin][0]:spans[twin][0] + n]
        area = lambda p: np.abs((p[:, 1, 0] - p[:, 0, 0]) * (p[:, 2, 1] - p[:, 0, 1]) - (p[:, 1, 1] - p[:, 0, 1]) * (p[:, 2, 0] - p[:, 0, 0]))
        a3 = np.linalg.norm(np.cross(verts[faces[:, 1]] - verts[faces[:, 0]], verts[faces[:, 2]] - verts[faces[:, 0]]), axis=1)[own].sum()
        print(f'KIT {self.name}: {len(faces) + int(half.sum())} triangles, {math.sqrt(area(uv[own]).sum() / a3) * size:.0f} texels per metre, uv filled {area(uv[own]).sum() / 2:.2f}, {len(self.parts)} parts')
        # both halves as one list of corners
        corner = lambda x: np.repeat(x, 3)
        P = verts[faces].reshape(-1, 3); N = normals; T = uv.reshape(-1, 2); K = np.c_[corner(part), corner(flags)]
        side = np.ones(len(P)); m = corner(half)
        turn = np.arange(len(P)).reshape(-1, 3)[half][:, ::-1].reshape(-1)
        P, N, T, K, B, side = (np.concatenate(z) for z in ((P, P[turn] * [-1, 1, 1]), (N, N[turn] * [-1, 1, 1]), (T, T[turn]), (K, K[turn]), (belts, belts[turn]), (side, -side[turn])))
        return dict(position=P, normal=N, uv=T, part=K[:, 0].copy(), flag=K[:, 1].copy(), side=side, belt=B), colour, surface

    # ---- paint
    def shade(self, me, dirt, ground, top):
        for name in self.names:
            s = dict(rough=.6, metal=0., wear=.5, worn='#b8b2a6', dirt='#5d4e3e', panel=None, glow=0., team=0., second=None, grain=.5, line=.8, joint=.011, dust=.30, rivets=0., veins=None, light='#5ff0e0'); s.update(self.palette[name])
            mat = bpy.data.materials.new(name); mat.use_nodes = True; me.materials.append(mat)
            t = mat.node_tree; t.nodes.clear(); n, l = t.nodes, t.links

            def node(kind, inputs=(), **attributes):
                q = n.new('ShaderNode' + kind)
                for a, b in attributes.items(): setattr(q, a, b)
                for a, b in (inputs.items() if isinstance(inputs, dict) else enumerate(inputs)):
                    if b is None: continue
                    if isinstance(b, bpy.types.NodeSocket): l.new(b, q.inputs[a])
                    else: q.inputs[a].default_value = b
                return q
            m = lambda op, a, b=None, c=None: node('Math', [a, b, c], operation=op).outputs[0]
            clamp = lambda a: node('Clamp', [a]).outputs[0]
            step = lambda a, lo, hi: node('MapRange', {'Value': a, 'From Min': lo, 'From Max': hi}, interpolation_type='SMOOTHSTEP').outputs[0]
            def mix(f, a, b):
                q = n.new('ShaderNodeMix'); q.data_type = 'RGBA'; q.clamp_factor = True
                for key, value in ((0, f), (6, a), (7, b)):
                    if isinstance(value, bpy.types.NodeSocket): l.new(value, q.inputs[key])
                    else: q.inputs[key].default_value = (*value, 1) if key else value
                return q.outputs[2]
            geo = node('NewGeometry'); at = geo.outputs['Position']; normal = geo.outputs['Normal']
            noise = lambda scale, detail=3., rough=.55, shift=0.: node('TexNoise', {'Vector': node('VectorMath', [at, (shift, shift * .7, shift * .3)], operation='ADD').outputs[0], 'Scale': scale, 'Detail': detail, 'Roughness': rough}).outputs[0]
            ao = node('AmbientOcclusion', {'Distance': .55}, samples=8).outputs['AO']
            near = node('AmbientOcclusion', {'Distance': .09}, samples=8).outputs['AO']
            soft = node('Bevel', {'Radius': .022}, samples=6).outputs[0]
            edge = m('SUBTRACT', 1., node('VectorMath', [soft, normal], operation='DOT_PRODUCT').outputs['Value'])
            convex = m('MULTIPLY', step(edge, .015, .12), step(near, .55, .9))
            base = srgb(s['colour']); paint = base
            if s['second']: paint = mix(step(noise(.9, 1.), .45, .55), base, srgb(s['second']))
            # the plane that faces the surface, for everything drawn on plates
            xyz = node('SeparateXYZ', [at]).outputs; nx = [m('ABSOLUTE', q) for q in node('SeparateXYZ', [normal]).outputs]
            isx = m('GREATER_THAN', nx[0], m('MAXIMUM', nx[1], nx[2])); isy = m('MULTIPLY', m('GREATER_THAN', nx[1], nx[2]), m('SUBTRACT', 1., isx)); isz = m('SUBTRACT', 1., m('ADD', isx, isy))
            pick = lambda a, b, c: m('ADD', m('ADD', m('MULTIPLY', isx, a), m('MULTIPLY', isy, b)), m('MULTIPLY', isz, c))
            across, along = pick(xyz[1], xyz[0], xyz[1]), pick(xyz[2], xyz[2], xyz[0]); tinted = lambda c: c if isinstance(c, bpy.types.NodeSocket) else (*c, 1)
            plane = lambda shift=0.: node('CombineXYZ', [m('ADD', across, 3.17 + shift), m('ADD', along, 2.31 + shift), 0.]).outputs[0]
            if s['panel']:
                w, h = s['panel']
                def wall(shift, size, smooth=.15):
                    q = node('TexBrick', {'Vector': plane(shift), 'Color1': (0, 0, 0, 1), 'Color2': (1, 1, 1, 1), 'Mortar': (.5, .5, .5, 1), 'Scale': 1., 'Mortar Size': size, 'Mortar Smooth': smooth, 'Bias': 0., 'Brick Width': w, 'Row Height': h}, offset=.27, offset_frequency=2, squash=1.7, squash_frequency=3)
                    return node('RGBToBW', [q.outputs[0]]).outputs[0], q.outputs[1]
                tone, joint = wall(0., s['joint']); cut = step(noise(.62, 1., .5, 13.), .47, .49); joint = m('MULTIPLY', joint, cut); lip = m('MULTIPLY', m('MULTIPLY', wall(s['joint'] * 1.6, s['joint'])[1], cut), m('SUBTRACT', 1., joint))
                paint = node('HueSaturation', {'Color': tinted(paint), 'Value': m('ADD', .90, m('MULTIPLY', tone, .20))}).outputs[0]
                paint = mix(m('MULTIPLY', joint, s['line']), paint, tuple(c * .10 for c in base)); paint = mix(m('MULTIPLY', lip, s['line'] * .28), paint, (1, 1, 1))
                if s['rivets']:
                    # heads along the joints: a light top on a dark ring
                    near_joint = step(wall(0., s['rivets'] * .42, 0.)[1], .4, .6); dots = lambda shift: node('TexVoronoi', {'Vector': plane(shift), 'Scale': 1 / s['rivets'], 'Randomness': 0.}, voronoi_dimensions='2D').outputs['Distance']
                    paint = mix(m('MULTIPLY', m('MULTIPLY', near_joint, step(dots(-.006), .26, .16)), .75), paint, tuple(c * .12 for c in base)); paint = mix(m('MULTIPLY', m('MULTIPLY', near_joint, step(dots(.004), .16, .08)), .55), paint, srgb(s['worn']))
            veins = None
            if s['veins']:
                scale, width = s['veins']; bent = node('VectorMath', [at, node('VectorMath', [node('TexNoise', {'Vector': at, 'Scale': scale * .8}).outputs[1], (.35 / scale,) * 3], operation='MULTIPLY').outputs[0]], operation='ADD').outputs[0]
                edge_of = node('TexVoronoi', {'Vector': bent, 'Scale': scale}, feature='DISTANCE_TO_EDGE').outputs['Distance']; veins = step(edge_of, width * scale, width * scale * .4); paint = mix(step(edge_of, width * scale * 3.2, width * scale), paint, tuple(c * .25 for c in base))
            grain = m('ADD', m('MULTIPLY', noise(3.1, 4.), .5), m('MULTIPLY', noise(17., 3., .6, 5.), .5))
            paint = node('HueSaturation', {'Color': tinted(paint), 'Value': m('ADD', 1 - .3 * s['grain'], m('MULTIPLY', grain, .6 * s['grain']))}).outputs[0]
            # chips along edges and scratches on faces
            chips = m('MULTIPLY', convex, step(noise(9., 5., .75, 2.), .36, .50))
            spots = m('MULTIPLY', step(noise(15., 6., .8, 9.), .63, .66), .8)
            worn = clamp(m('MULTIPLY', m('ADD', chips, spots), s['wear']))
            paint = mix(worn, paint, srgb(s['worn']))
            bright = m('MULTIPLY', convex, .30 * min(1, s['wear'] * 2)); paint = mix(bright, paint, (1, 1, 1))
            # lighter towards the top, dust on what faces up, streaks on what stands
            up = node('SeparateXYZ', [normal]).outputs[2]; rise = m('MULTIPLY', xyz[2], 1 / max(top, .1))
            paint = node('HueSaturation', {'Color': paint, 'Value': m('ADD', .80, m('MULTIPLY', clamp(rise), .28))}).outputs[0]
            dust = m('MULTIPLY', m('MULTIPLY', step(up, .55, .95), step(noise(2.3, 5., .65, 4.), .42, .68)), s['dust'] * min(1, dirt * 1.6)); paint = mix(dust, paint, srgb(s['dirt']))
            long = node('TexNoise', {'Vector': node('VectorMath', [at, (13., 13., 1.1)], operation='MULTIPLY').outputs[0], 'Scale': 1., 'Detail': 3.}).outputs[0]
            streak = m('MULTIPLY', m('MULTIPLY', step(m('ABSOLUTE', up), .75, .35), step(long, .54, .72)), .42 * min(1, dirt * 1.6)); paint = mix(streak, paint, tuple(c * .35 for c in srgb(s['dirt'])))
            # dirt from below and in corners
            low = m('MULTIPLY', step(xyz[2], ground, .0), .85); corner = m('SUBTRACT', 1., near)
            soil = clamp(m('MULTIPLY', m('ADD', m('MULTIPLY', low, step(noise(4.5, 4., .6, 3.), .32, .72)), m('MULTIPLY', corner, .7)), dirt * s['dirty'] if 'dirty' in s else dirt))
            paint = mix(soil, paint, srgb(s['dirt']))
            paint = mix(m('MULTIPLY', corner, .55), paint, (.012, .011, .010))
            glow = s['glow']
            if glow >= .5: paint = (*base, 1)
            if veins: paint = mix(veins, paint, srgb(s['light'])); glow = veins
            rough = clamp(m('ADD', m('ADD', s['rough'], m('MULTIPLY', m('MAXIMUM', soil, dust), .35)), m('MULTIPLY', m('SUBTRACT', grain, .5), .25)))
            metal = clamp(m('ADD', s['metal'], m('MULTIPLY', worn, .7 if s['metal'] < .5 else 0.)))
            if s['metal']: metal = m('MULTIPLY', metal, m('SUBTRACT', 1., m('MULTIPLY', soil, .8)))
            clean = m('SUBTRACT', 1., clamp(m('ADD', worn, m('MULTIPLY', soil, .8))))
            sockets = [paint, node('CombineColor', [rough, metal, glow]).outputs[0],
                       node('CombineColor', [m('MULTIPLY', clean, s['team']), ao, 0.]).outputs[0]]
            light = node('Emission', [None, 1.]); out = node('OutputMaterial'); l.new(light.outputs[0], out.inputs[0])
            mat['passes'] = 3; self.passes = getattr(self, 'passes', {}); self.passes[mat.name] = (light, sockets)

    def bake(self, o, size, samples):
        sc = bpy.context.scene; sc.render.engine = 'CYCLES'; sc.cycles.device = 'CPU'; sc.cycles.samples = samples; sc.cycles.use_denoising = False
        sc.render.bake.margin = 6; sc.render.bake.use_clear = True
        floor = bpy.data.meshes.new('floor'); floor.from_pydata([(-20, -20, -.01), (20, -20, -.01), (20, 20, -.01), (-20, 20, -.01)], [], [[0, 1, 2, 3]])
        bpy.context.collection.objects.link(bpy.data.objects.new('floor', floor))
        layers = []
        for i in range(3):
            image = bpy.data.images.new(f'p{i}', size, size, float_buffer=True); image.colorspace_settings.name = 'Non-Color'
            for mat in o.data.materials:
                light, sockets = self.passes[mat.name]; t = mat.node_tree
                if isinstance(sockets[i], bpy.types.NodeSocket): t.links.new(sockets[i], light.inputs[0])
                else:
                    for link in list(light.inputs[0].links): t.links.remove(link)
                    light.inputs[0].default_value = sockets[i]
                q = t.nodes.get('target') or t.nodes.new('ShaderNodeTexImage'); q.name = 'target'; q.image = image; t.nodes.active = q
            bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active = o
            bpy.ops.object.bake(type='EMIT')
            px = np.empty(size * size * 4, np.float32); image.pixels.foreach_get(px); layers.append(np.clip(px.reshape(size, size, 4)[::-1], 0, 1))
        rgb = layers[0][..., :3]; rgb = np.where(rgb <= .0031308, rgb * 12.92, 1.055 * np.maximum(rgb, 1e-6) ** (1 / 2.4) - .055)
        byte = lambda a: np.clip(a * 255 + .5, 0, 255).astype(np.uint8)
        return byte(np.dstack([rgb, layers[2][..., 0]])), byte(np.dstack([layers[1][..., :3], layers[2][..., 1]]))


def corner_normals(verts, tri, angle):
    """Smooth across edges flatter than `angle`, weighted by face area so that large faces stay flat."""
    p = verts[tri]; n = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]); size = np.linalg.norm(n, axis=1, keepdims=True); unit = n / np.maximum(size, 1e-12)
    key = np.round(verts * 5e4).astype(np.int64); _, weld = np.unique(key, axis=0, return_inverse=True); weld = weld.reshape(-1)
    around = {}
    for f, t in enumerate(tri):
        for v in t: around.setdefault(weld[v], []).append(f)
    out = np.empty((len(tri), 3, 3)); limit = math.cos(math.radians(angle))
    for f, t in enumerate(tri):
        for c, v in enumerate(t):
            near = np.array(around[weld[v]]); near = near[unit[near] @ unit[f] > limit]
            s = n[near].sum(0); k = np.linalg.norm(s); out[f, c] = s / k if k > 1e-12 else unit[f]
    return out.reshape(-1, 3)

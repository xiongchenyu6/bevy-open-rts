"""Neutral: what stood here before the war, and what everybody fights for. Weathered concrete, rusty steel, faded ochre, teal and off-white paint, ore and
crystals. Metres, x right, y forward, z up."""
from kit import *
from mathutils.bvhtree import BVHTree

PALETTE = {
    # ground and stone
    'rock': dict(colour='#6d5f59', rough=.88, wear=.30, worn='#a89a8c', dirt='#43352c', grain=.9, dust=.10, tint=.12, facet=.16, sheen=.10, stone=(6.5, .26)),
    'rockdark': dict(colour='#4d4447', rough=.85, wear=.28, worn='#8d7f7c', dirt='#33292a', grain=.9, dust=.08, tint=.12, facet=.18, sheen=.10, stone=(7., .26)),
    'ore': dict(colour='#594c48', rough=.85, wear=.28, worn='#9c8b7c', dirt='#3a2c25', grain=.9, dust=.08, tint=.12, facet=.18, sheen=.10, stone=(7., .26), seam=(2.3, .015, '#f0a31e')),
    'gold': dict(colour='#e8a01c', rough=.20, metal=.70, wear=.60, worn='#fff0b0', dirt='#3a2410', grain=.15, dust=.0, dirty=.5, tint=.06, facet=.30, sheen=.42, deep='#7a3a0a', high='#ffe78c', glint=.45),
    'copper': dict(colour='#cf6a2a', rough=.24, metal=.70, wear=.60, worn='#ffd9b0', dirt='#331c10', grain=.15, dust=.0, dirty=.5, tint=.06, facet=.30, sheen=.42, deep='#5e220c', high='#ffc08a', glint=.35),
    'crystal': dict(colour='#ab1765', rough=.12, wear=.50, worn='#ffc6e2', dirt='#450c30', grain=.15, dust=.0, dirty=.10, tint=.08, facet=.30, sheen=.40, deep='#530838', high='#ff88c0', foot='#ff2f92', tip='#f77fb8', inner=(.17, .03)),
    # what people left
    'wood': dict(colour='#9a6e42', rough=.82, wear=.45, worn='#c9a77a', dirt='#4a3524', grain=.6, dust=.10, tint=.16, wood=.36),
    'plank': dict(colour='#7d6048', rough=.86, wear=.40, worn='#b39a7c', dirt='#43321f', grain=.6, dust=.10, tint=.20, wood=.42),
    'steel': dict(colour='#6b665f', rough=.42, metal=.75, wear=.5, worn='#c2bdb2', dirt='#4a3222', tint=.08, rust=.35),
    'dark': dict(colour='#34322f', rough=.6, metal=.3, wear=.45, worn='#7f776b', dirt='#4d3a29', tint=.08),
    'strap': dict(colour='#e0a63a', rough=.75, wear=.25, worn='#f3d695', dirt='#5c4022', tint=.05),
    'cloth': dict(colour='#e6ddc9', crease=.16, rough=.88, wear=.10, worn='#fff8ea', dirt='#7a664c', grain=.5, dust=.12, tint=.05),
    'clothred': dict(colour='#d0662c', crease=.16, rough=.88, wear=.10, worn='#f0a070', dirt='#6a4226', grain=.5, dust=.12, tint=.05),
    'canvas': dict(colour='#ddd4bf', crease=.13, rough=.90, wear=.12, worn='#f6eedc', dirt='#7a664c', grain=.6, dust=.16, tint=.05),
    'canvasdark': dict(colour='#a89d86', rough=.92, wear=.10, worn='#cfc4aa', dirt='#5c4c38', grain=.6, dust=.10, tint=.06),
    'tarp': dict(colour='#5b6a5c', second='#75816b', rough=.82, wear=.30, worn='#b4b59a', dirt='#5c4932', grain=.7, dust=.20, tint=.05, crease=.20),
    'tarpochre': dict(colour='#ab8246', second='#c19c62', rough=.86, wear=.30, worn='#e0c795', dirt='#57422c', grain=.7, dust=.16, tint=.05, crease=.20),
    'bag': dict(colour='#b39c74', rough=.95, wear=.15, worn='#d8c59c', dirt='#5d4a33', grain=.8, dust=.10, tint=.12),
    'green': dict(colour='#2c8a50', rough=.6, wear=.35, worn='#9fc4a4', dirt='#4c4030', grain=.4, dust=.08, tint=.02),
    'signal': dict(colour='#a6ff5c', glow=1., rough=.4, wear=.0, grain=0., dust=0.),
    # what still works
    'team': dict(colour='#dcdcdc', team=1., rough=.50, wear=.45, worn='#a39a8c', dirt='#6b543c', dust=.14, tint=.03),
    'concrete': dict(colour='#8f897d', panel=(1.3, 1.3), rough=.88, wear=.25, worn='#b9b3a4', dirt='#66533f', grain=.9, joint=.014, tint=.04, stone=(1.5, .10)),
    'cast': dict(colour='#99917f', panel=(1.7, .15), rough=.90, wear=.30, worn='#c4bca8', dirt='#5d4c39', grain=1., joint=.010, line=.45, tint=.03, stone=(1.3, .12)),
    'gun': dict(colour='#3b3a38', rough=.36, metal=.7, wear=.5, worn='#a9a49a', tint=.03),
    'ochre': dict(colour='#b98a42', panel=(.9, .5), rough=.55, wear=.65, worn='#6e4a30', dirt='#5a3a22', line=.5, tint=.05, rust=.34),
    'teal': dict(colour='#4a706a', panel=(.8, .5), rough=.52, wear=.60, worn='#b9c2b4', dirt='#5a3e28', line=.6, tint=.05, rust=.36),
    'white': dict(colour='#d6cfbd', panel=(.8, .5), rough=.58, wear=.55, worn='#7a5a42', dirt='#6e5338', line=.6, tint=.05, rust=.26),
    'tealround': dict(colour='#4a706a', rough=.52, wear=.60, worn='#b9c2b4', dirt='#5a3e28', tint=.05, rust=.36),
    'whiteround': dict(colour='#d6cfbd', rough=.55, wear=.50, worn='#7a5a42', dirt='#6e5338', tint=.05, rust=.24),
    'rust': dict(colour='#784a30', rough=.86, metal=.2, wear=.4, worn='#b07a50', dirt='#3a2418', grain=.9, tint=.10, rust=.55),
    'metal': dict(colour='#86817a', rough=.32, metal=.9, wear=.5, worn='#d8d3c8', dirt='#4a3526', tint=.05),
    'asphalt': dict(colour='#4d4a47', rough=.92, wear=.20, worn='#77736c', dirt='#5d4a36', grain=.8, dust=.30, tint=.02, stone=(1.1, .08)),
    'burnt': dict(colour='#3b332e', rough=.82, metal=.2, wear=.45, worn='#7a6350', dirt='#2a1e17', grain=1., tint=.08, rust=.62),
    'oldteal': dict(colour='#567c75', rough=.66, wear=.70, worn='#b3b6a4', dirt='#5a3a24', tint=.07, rust=.66),
    'oldwhite': dict(colour='#cfc7b2', rough=.70, wear=.65, worn='#7a5a42', dirt='#6e5338', tint=.06, rust=.50),
    'oldochre': dict(colour='#b48c4c', rough=.66, wear=.70, worn='#6e4a30', dirt='#5a3a24', tint=.07, rust=.60),
    'brick': dict(colour='#94543a', panel=(.17, .075), rough=.92, wear=.35, worn='#c08a6c', dirt='#57463a', grain=1., joint=.010, line=.55, tint=.10),
    'bricks': dict(colour='#94543a', rough=.92, wear=.35, worn='#c08a6c', dirt='#57463a', grain=1., tint=.20),
    'plaster': dict(colour='#cbbfa4', rough=.92, wear=.40, worn='#94543a', dirt='#6b5a45', grain=.9, dust=.12, tint=.04, stone=(1.6, .10)),
    'plasterteal': dict(colour='#7fa39a', rough=.92, wear=.40, worn='#cbbfa4', dirt='#5f5443', grain=.9, dust=.12, tint=.04, stone=(1.6, .10)),
    'charred': dict(colour='#40342b', rough=.92, wear=.40, worn='#7a6450', dirt='#2c211a', grain=.8, tint=.12, wood=.40),
    'bone': dict(colour='#d8ccb0', rough=.72, wear=.30, worn='#f6efdc', dirt='#6e573c', grain=.7, dust=.10, tint=.06, stone=(5., .10)),
    'water': dict(colour='#2f5a5e', rough=.08, metal=.2, wear=.0, grain=.15, dust=.0),
    'rubber': dict(colour='#24221f', rough=.88, wear=.0, dirt='#66533f', tint=.08),
    'oil': dict(colour='#1a1613', rough=.22, wear=.0, grain=.2, dust=.0),
    'glass': dict(colour='#1c3036', rough=.12, metal=.3, wear=.0, grain=.1, dust=.25),
    'glow': dict(colour='#ffd08a', glow=1., rough=.4, wear=.0, grain=0., dust=0.),
    'flame': dict(colour='#ff9436', glow=.8, rough=.4, wear=.0, grain=0., dust=0.),
}


class Old(Model):
    """A kit model with three additions. Triangles that no camera above the horizon can see are dropped before painting, so the picture is spent on what is seen.
    Every solid and every facet gets its own brightness (palette: `tint`, `facet`). Solids with an axis run from a glowing foot to a pale tip (palette: `foot`, `tip`,
    `inner` = glow at the foot and at the tip)."""

    def finish(self, size=512, **k):
        self.trim(); return super().finish(size, **k)

    def trim(self, sunk=.07):
        """Rays from every triangle to the sky on all sides; what never gets out belongs to the inside or the underside. Parts that move only hide themselves."""
        rings = ((14, 12), (32, 12), (52, 10), (72, 6), (89, 1)); sky = [V((math.cos(a) * math.cos(e), math.sin(a) * math.cos(e), math.sin(e))) for up, n in rings for e in [math.radians(up)] for a in [2 * math.pi * (i + up / 90) / n for i in range(n)]]
        around = sky + [V((d.x, d.y, -d.z)) for d in sky[:34]]; tilts = {'spin', 'sway', 'lid', 'gun', 'leg', 'shin', 'foot', 'wheel', 'steer', 'track'}
        def moving(p):
            while p:
                if self.parts[p]['kind'] in tilts and not (self.parts[p]['kind'] == 'spin' and abs(self.parts[p]['axis'][2]) > .99): return True
                p = self.parts[p]['parent']
            return False
        shape = []
        for q in self.solids: me = q['mesh']; shape.append(([v.co.copy() for v in me.vertices], [tuple(f.vertices) for f in me.polygons]))
        hidden = {}
        for part in {q['part'] for q in self.solids}:
            own = [i for i, q in enumerate(self.solids) if q['part'] == part]; verts, tris = [], []
            for i in own:
                for s in (1, -1) if self.solids[i]['half'] else (1,): base = len(verts); verts += [V((v.x * s, v.y, v.z)) for v in shape[i][0]]; tris += [tuple(base + k for k in t) for t in shape[i][1]]
            tree = BVHTree.FromPolygons(verts, tris); directions = around if moving(part) else sky
            for i in own:
                q = self.solids[i]; root = i if q['twin'] is None else q['twin']; out = np.ones(len(shape[i][1]), bool)
                for f, t in enumerate(shape[i][1]):
                    a, b, c = (shape[i][0][k] for k in t); n = (b - a).cross(c - a)
                    if n.length < 1e-10: continue
                    n.normalize(); k = min(7, max(1, math.ceil(max((b - a).length, (c - b).length, (a - c).length) / .07)))
                    spots = [(.86, .07, .07), (.07, .86, .07), (.07, .07, .86)] + [(1 - (u + v + 2 / 3) / k, (u + 1 / 3) / k, (v + 1 / 3) / k) for u in range(k) for v in range(k - u)]
                    for s in (1, -1) if q['half'] else (1,):
                        flip = V((s, 1, 1)); up = n * flip; free = [d for d in directions if d.dot(up) > .03]
                        for w in spots:
                            p = (a * w[0] + b * w[1] + c * w[2]) * flip + up * .002
                            if (part == 0 and p.z < -sunk) or all(tree.ray_cast(p, d)[0] for d in free): continue
                            out[f] = False; break
                        if not out[f]: break
                hidden[root] = hidden.get(root, True) & out
        for i, q in enumerate(self.solids):
            gone = hidden[i if q['twin'] is None else q['twin']]
            if not gone.any(): continue
            bm = bmesh.new(); bm.from_mesh(q['mesh']); bm.faces.ensure_lookup_table(); bmesh.ops.delete(bm, geom=[bm.faces[f] for f in np.where(gone)[0]], context='FACES'); bm.to_mesh(q['mesh']); bm.free()
        keep = [i for i, q in enumerate(self.solids) if len(q['mesh'].polygons)]; place = {i: k for k, i in enumerate(keep)}
        self.solids = [{**self.solids[i], 'twin': None if self.solids[i]['twin'] is None else place[self.solids[i]['twin']]} for i in keep]

    def shade(self, me, dirt, ground, top):
        """Adds to the paint of the kit what these palette words ask for:
        tint, facet   how much solids and facets differ in brightness          sheen, deep, high   light that runs across every facet, from a dark to a bright colour
        stone         (cells per metre, strength) of the breaks in rock        foot, tip, inner    colours at both ends of an axis and glow (at the foot, at the tip)
        seam          (per metre, width, colour) of metal in rock              glint               glow of the few facets that catch the sun
        rust          how much of the paint is gone                            wood                strength of the grain along the board
        crease        strength of the folds in cloth that lay packed for years"""
        rows, places = [], []  # red: shade of the solid, green: shade of the facet, blue: way along the axis, alpha: way across the facet; place in the frame of the solid, longest side first
        for i, q in enumerate(self.solids):
            mesh = q['mesh']; co = np.array([v.co for v in mesh.vertices]); tri = np.array([tuple(f.vertices) for f in mesh.polygons]); root = i if q['twin'] is None else q['twin']; row = np.ones((len(tri), 3, 4)); own = random.Random(root * 71 + 5); row[..., 0] = own.random()
            normal = np.cross(co[tri[:, 1]] - co[tri[:, 0]], co[tri[:, 2]] - co[tri[:, 0]]); size = np.linalg.norm(normal, axis=1, keepdims=True); normal /= np.maximum(size, 1e-12); plane = {}
            for f, k in enumerate(map(tuple, np.round(normal * 9).astype(int))): plane.setdefault(k, []).append(f)
            for k, f in plane.items():
                r = random.Random(f'{root}{k}'); row[f, :, 1] = r.random(); way = np.array([r.uniform(-1, 1) for _ in range(3)]); way -= normal[f[0]] * (way @ normal[f[0]]); w = co[tri[f]] @ way; row[f, :, 3] = (w - w.min()) / max(np.ptp(w), 1e-9)
            if q.get('axis'): a, b = map(np.array, q['axis']); row[..., 2] = np.clip((co[tri] - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
            rows.append(row.reshape(-1, 4)); edges = (co[tri] - co[tri[:, [1, 2, 0]]]).reshape(-1, 3); _, frame = np.linalg.eigh(edges.T @ edges); shift = np.array([own.uniform(0, 40) for _ in range(3)])
            places.append(np.c_[(co[tri].reshape(-1, 3) - co.mean(0)) @ frame[:, ::-1] + shift, np.ones(len(tri) * 3)])
        for name, data in (('own', rows), ('place', places)): me.color_attributes.new(name=name, type='FLOAT_COLOR', domain='CORNER').data.foreach_set('color', np.vstack(data).astype(np.float32).reshape(-1))
        super().shade(me, dirt, ground, top)
        for name in self.names:
            s = {**dict(tint=.07, facet=0., sheen=0., deep=None, stone=None, seam=None, foot=None, inner=None, glint=0., rust=0., wood=0., crease=0.), **self.palette[name]}
            if s.get('glow', 0) >= .5: continue
            light, sockets = self.passes[name]; t = light.id_data
            def node(kind, *inputs, **settings):
                q = t.nodes.new('ShaderNode' + kind)
                for a, b in settings.items(): setattr(q, a, b)
                for i, v in enumerate(inputs):
                    if isinstance(v, bpy.types.NodeSocket): t.links.new(v, q.inputs[i])
                    elif v is not None: q.inputs[i].default_value = v
                return q
            m = lambda op, *a: node('Math', *a, operation=op).outputs[0]; ramp = lambda a, lo, hi: node('MapRange', a, lo, hi, interpolation_type='SMOOTHSTEP').outputs[0]; at = node('NewGeometry').outputs['Position']
            def mix(f, a, colour):
                q = node('Mix', data_type='RGBA'); t.links.new(f, q.inputs[0]); t.links.new(a, q.inputs[6])
                if isinstance(colour, bpy.types.NodeSocket): t.links.new(colour, q.inputs[7])
                else: q.inputs[7].default_value = (*srgb(colour), 1)
                return q.outputs[2]
            def plain(colour): q = node('RGB').outputs[0]; q.default_value = (*srgb(colour), 1); return q
            def value(a, v): q = node('HueSaturation'); t.links.new(a, q.inputs['Color']); t.links.new(v, q.inputs['Value']); return q.outputs[0]
            def noise(scale, detail=3., rough=.55, stretch=(1, 1, 1), of=at): return node('TexNoise', node('VectorMath', of, stretch, operation='MULTIPLY').outputs[0], None, scale, detail, rough).outputs[0]
            def cover(mask, rough, metal): q = node('SeparateColor', sockets[1]).outputs; fade = lambda a, b: m('ADD', m('MULTIPLY', a, m('SUBTRACT', 1., mask)), m('MULTIPLY', mask, b)); sockets[1] = node('CombineColor', fade(q[0], rough), fade(q[1], metal), q[2]).outputs[0]
            read = node('Attribute', attribute_name='own'); own = node('SeparateColor', read.outputs['Color']).outputs; across = read.outputs['Alpha']; paint = sockets[0]; middle = lambda a, k: m('MULTIPLY', m('SUBTRACT', a, .5), 2 * k)
            if s['stone'] or s['seam']: bent = node('VectorMath', at, node('VectorMath', node('TexNoise', at, None, 3.).outputs[1], (.16,) * 3, operation='MULTIPLY').outputs[0], operation='ADD').outputs[0]
            if s['stone']:
                scale, k = s['stone']; cell = node('SeparateColor', node('TexVoronoi', bent, None, scale).outputs['Color']).outputs[0]; crack = node('TexVoronoi', bent, None, scale * .5, feature='DISTANCE_TO_EDGE').outputs['Distance']
                paint = value(paint, m('ADD', 1., middle(cell, k))); paint = mix(m('MULTIPLY', m('MULTIPLY', ramp(crack, .030, .0), ramp(noise(1.7, 2.), .46, .60)), k * 2.6), paint, '#15100f')
            if s['seam']:
                scale, width, colour = s['seam']; far = node('TexVoronoi', node('VectorMath', bent, (3.7, 1.9, 5.3), operation='ADD').outputs[0], None, scale, feature='DISTANCE_TO_EDGE').outputs['Distance']; wide = m('MULTIPLY', m('POWER', noise(4., 2.), 3.), 6.5 * width * scale); line = m('MULTIPLY', m('LESS_THAN', far, wide), m('GREATER_THAN', noise(1.6, 2., .5, of=bent), .49)); line = m('MAXIMUM', line, m('GREATER_THAN', noise(11., 5., .7), .665))
                paint = mix(line, paint, mix(m('GREATER_THAN', noise(16., 2.), .52), plain(colour), '#ffe08a')); cover(line, .40, .6)
            if s['wood']:
                frame = node('Attribute', attribute_name='place').outputs['Color']; long = noise(1., 4., .6, (1.6, 26., 26.), frame); wide = noise(1., 2., .5, (.7, 7., 7.), frame); paint = value(paint, m('ADD', 1., m('ADD', m('MULTIPLY', m('SUBTRACT', long, .5), 2.6 * s['wood']), m('MULTIPLY', m('SUBTRACT', wide, .5), 1.6 * s['wood']))))
            if s['crease']:
                place = node('SeparateXYZ', node('Attribute', attribute_name='place').outputs['Color']).outputs; paint = value(paint, m('ADD', 1., middle(noise(3., 3., .6, (1., 3., 1.)), 1.6 * s['crease'])))
                for way, every in ((place[0], .40), (place[1], .33)): run = m('FRACT', m('ADD', m('DIVIDE', way, every), m('MULTIPLY', noise(2.2, 2.), .3))); line = lambda at: ramp(m('ABSOLUTE', m('SUBTRACT', run, at)), .07, .0); paint = value(paint, m('ADD', 1., m('MULTIPLY', m('SUBTRACT', line(.46), line(.55)), s['crease'])))
            if s['rust']:
                k = s['rust']; blot = ramp(m('ADD', noise(2.3, 6., .72), m('MULTIPLY', noise(.8, 1.), .35)), .80 - .22 * k, .87 - .22 * k); run = ramp(noise(1., 3., .6, (11., 11., .9)), .72 - .16 * k, .80 - .16 * k); up = node('SeparateXYZ', node('NewGeometry').outputs['Normal']).outputs[2]
                mask = m('MINIMUM', 1., m('ADD', blot, m('MULTIPLY', run, m('MULTIPLY', ramp(m('ABSOLUTE', up), .75, .35), .7)))); paint = mix(m('MULTIPLY', mask, .92), paint, mix(ramp(noise(7., 4., .7), .40, .62), paint, '#8a4b25')); paint = mix(m('MULTIPLY', mask, ramp(noise(5., 4., .7), .50, .66)), paint, '#4e2a1a'); cover(mask, .9, .1)
            if s['deep']: shine = m('ADD', m('MULTIPLY', across, .6), m('MULTIPLY', own[1], .4)); paint = mix(m('MULTIPLY', ramp(shine, .42, .05), .80), paint, s['deep']); paint = mix(m('MULTIPLY', ramp(shine, .60, .95), .85), paint, s['high'])
            if s['foot']: paint = mix(m('MULTIPLY', ramp(own[2], .50, .0), .9), paint, s['foot']); paint = mix(m('MULTIPLY', ramp(own[2], .70, 1.), .55), paint, s['tip'])
            sockets[0] = value(paint, m('ADD', 1., m('ADD', middle(own[0], s['tint']), m('ADD', middle(own[1], s['facet']), middle(across, s['sheen'])))))
            if s['inner'] or s['glint']:
                low, high = s['inner'] or (0., 0.); old = node('SeparateColor', sockets[1]).outputs; glow = m('MULTIPLY', m('ADD', high, m('MULTIPLY', ramp(own[2], .55, .0), low - high)), m('ADD', .3, m('MULTIPLY', across, 1.4)))
                sockets[1] = node('CombineColor', old[0], old[1], m('ADD', glow, m('MULTIPLY', ramp(own[1], .90, .97), s['glint']))).outputs[0]


# ---- stone, metal and crystal: solids with flat facets, cut out of a block by planes
def carve(planes, reach=1., weld=.07):
    """What is left of a cube when everything beyond the planes (direction, distance) is cut off: vertices and faces."""
    bm = bmesh.new(); bmesh.ops.create_cube(bm, size=2 * reach)
    for n, d in planes:
        n = V(n).normalized(); bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=n * d, plane_no=n, clear_outer=True, dist=1e-6); rim = [e for e in bm.edges if e.is_boundary]
        if rim: bmesh.ops.contextual_create(bm, geom=rim)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=weld); bm.verts.index_update(); out = [v.co.copy() for v in bm.verts], [[v.index for v in f.verts] for f in bm.faces]; bm.free(); return out


def sphere(n, r, jitter=.35):
    """n directions spread evenly, then shaken."""
    for i in range(n):
        z = 1 - 2 * (i + .5) / n; a = i * 2.39996; q = math.sqrt(1 - z * z); yield V((math.cos(a) * q + r.uniform(-jitter, jitter), math.sin(a) * q + r.uniform(-jitter, jitter), z + r.uniform(-jitter, jitter)))


def lean(angle, distance, z=0., out=0., spin=0.):
    """Place on a ring: something that stands at `angle`, turned to the outside and leaning outwards by `out` degrees."""
    a = math.radians(angle); return dict(at=(math.cos(a) * distance, math.sin(a) * distance, z), rot=(-out, spin, angle - 90))


def rock(m, material, at, size, rot=(0, 0, 0), corners=8, bevel=.016, seed=0, **k):
    """A block that broke along three directions and lost its corners. size = extent along x, y, z."""
    r = random.Random(f'{at}{size}{seed}'); planes = [(V(a) * s + V([r.uniform(-.24, .24) for _ in range(3)]), r.uniform(.74, .98)) for a in ((1, 0, 0), (0, 1, 0), (0, 0, 1)) for s in (-1, 1)]
    planes += [(d, r.uniform(.86, 1.12)) for d in sphere(corners, r)]; v, f = carve(planes, weld=.10); m.mesh(material, v, f, at=at, rot=rot, scale=V(size) / 2, sym=False, bevel=bevel, **{'smooth': 32, **k})


def nugget(m, material, at, size, rot=(0, 0, 0), corners=12, bevel=.007, seed=0, **k):
    """A lump of metal with sharp facets."""
    size = V((size,) * 3) if isinstance(size, (int, float)) else V(size); r = random.Random(f'{at}{tuple(size)}{seed}'); v, f = carve([(d, r.uniform(.70, .96)) for d in sphere(corners, r)], weld=.12)
    m.mesh(material, v, f, at=at, rot=rot, scale=size / 2, sym=False, bevel=bevel if min(size) > .11 else 0, **{'smooth': 4, **k})


def shard(m, material, at, to, r, sides=6, tips=4, bevel=.006, seed=0, broken=None, **k):
    """A crystal like quartz from `at` to `to`: a prism that ends in slanting faces. broken = directions of the faces where it snapped; there it glows."""
    a, b = V(at), V(to); d = b - a; q = random.Random(f'{at}{to}{r}{seed}'); turn = q.uniform(0, 1); high = d.length; straight = V((0, 0, 1)).rotation_difference(d)
    planes = [((math.cos(w), math.sin(w), q.uniform(.02, .07)), r * q.uniform(.78, 1.04)) for i in range(sides) for w in [2 * math.pi * (i + turn + q.uniform(-.16, .16)) / sides]]; top = V((q.uniform(-.25, .25) * r, q.uniform(-.25, .25) * r, high)); w0 = q.uniform(0, 6.28)
    for i, w in enumerate(broken or ()): n = straight.inverted() @ V(w).normalized(); planes.append((n, n.dot(top) + (r * .10 if i else 0)))
    if not broken:
        for i in range(tips): w = w0 + 2 * math.pi * (i + q.uniform(-.2, .2)) / tips; t = math.radians(q.uniform(48, 66)); n = V((math.cos(w) * math.sin(t), math.sin(w) * math.sin(t), math.cos(t))); planes.append((n, n.dot(top) * q.uniform(.95, 1.)))
    v, f = carve([((0, 0, -1), 0.)] + planes, reach=high * 1.1 + r, weld=r * .14); m.mesh(material, [a + straight @ p for p in v], f, sym=False, bevel=bevel if r > .055 else 0, **{'smooth': 4, **k}); m.solids[-1]['axis'] = (tuple(b), tuple(a)) if broken else (tuple(a), tuple(b))


def spray(m, material, foot, angle, out, length, r, **k):
    """A crystal that leaves `foot` leaning by `out` degrees towards `angle`."""
    a, e = math.radians(angle), math.radians(out); shard(m, material, foot, V(foot) + V((math.cos(a) * math.sin(e), math.sin(a) * math.sin(e), math.cos(e))) * length, r, **k)


# ---- places, cloth, wood
def facing(m, up=(0, 0, 1)):
    """Turns the last solid, an open skin, so that its outside looks towards `up`."""
    me = m.solids[-1]['mesh']
    if sum((f.normal * f.area for f in me.polygons), V((0, 0, 0))).dot(V(up)) < 0: me.flip_normals()


def frame(at=(0, 0, 0), rot=(0, 0, 0)):
    """A place with its own directions: frame(...)(point, turn) gives `at` and `rot` for something that stands there."""
    turned = lambda a: Euler([math.radians(q) for q in a]).to_matrix().to_4x4(); T = Matrix.Translation(V(at)) @ turned(rot)
    def put(p=(0, 0, 0), turn=(0, 0, 0)): M = T @ Matrix.Translation(V(p)) @ turned(turn); return dict(at=tuple(M.translation), rot=tuple(math.degrees(q) for q in M.to_euler()))
    put.point = lambda *p: tuple(T @ V(p)); return put


def below(m, first=0, last=None):
    """Looks down on the solids made since `first`: height at (x, y), or None beside them."""
    verts, tris = [], []
    for q in m.solids[first:last]:
        for s in (1, -1) if q['half'] else (1,): base = len(verts); verts += [V((v.co.x * s, v.co.y, v.co.z)) for v in q['mesh'].vertices]; tris += [tuple(base + k for k in f.vertices) for f in q['mesh'].polygons]
    tree = BVHTree.FromPolygons(verts, tris)
    def look(x, y): hit = tree.ray_cast(V((x, y, 30)), V((0, 0, -1)))[0]; return hit.z if hit else None
    return look


def cloth(m, materials, places, over, weight=14., folds=(9, .02), lift=.012, wrap=False, each=1, seed=0, **k):
    """Cloth that sinks onto the solids made since `over` and onto the ground. places: rows of (x, y); wrap joins the last column to the first. materials change every `each` columns."""
    look = below(m, over); P = np.array(places, float); side = lambda a: np.pad(np.pad(a, ((1, 1), (0, 0)), 'edge'), ((0, 0), (1, 1)), 'wrap' if wrap else 'edge'); near = lambda a: (lambda q: (q[2:, 1:-1], q[:-2, 1:-1], q[1:-1, 2:], q[1:-1, :-2]))(side(a))
    gap = sum((a - P[..., 0]) ** 2 + (b - P[..., 1]) ** 2 for a, b in zip(near(P[..., 0]), near(P[..., 1]))) / 4; r = random.Random(seed); ring = [(0, 0)] + [(math.cos(a) * d, math.sin(a) * d) for a in np.linspace(0, 6.283, 8, False) for d in (.45, .85)]
    floor = np.array([[max(max(look(q[0] + x * w, q[1] + y * w) or 0., 0.) for x, y in ring) for q, w in zip(row, wide)] for row, wide in zip(P, np.sqrt(gap))]); z = np.full(floor.shape, floor.max() + .03); tight = floor > floor.max() * .6
    for _ in range(900): z = np.maximum(floor + lift, sum(near(z)) / 4 - weight * gap / 4)
    middle = P[tight].mean(0) if tight.any() else P.reshape(-1, 2).mean(0); way = np.arctan2(P[..., 1] - middle[1], P[..., 0] - middle[0]); high = floor.max(); loose = np.clip((high - z) / max(high, .01) * 1.6, 0, 1) * np.clip((z - floor - lift) * 30 + .35, 0, 1)
    n, amp = folds; wave = np.sin(n * way + r.uniform(0, 6)) + .5 * np.sin(n * 1.7 * way + r.uniform(0, 6)); out = P - middle; out /= np.maximum(np.linalg.norm(out, axis=2, keepdims=True), 1e-6); steep = np.clip((z - .04) * 12, 0, 1)
    P = P + out * ((wave + 1.3) * amp * loose * steep)[..., None]; z = np.maximum(z + wave * amp * loose * (1 - .6 * steep), .008); points = np.dstack([P, z]).reshape(-1, 3); rows, columns = z.shape; faces = {}
    for i in range(rows - 1):
        for j in range(columns if wrap else columns - 1): q = [i * columns + j, i * columns + (j + 1) % columns, (i + 1) * columns + (j + 1) % columns, (i + 1) * columns + j]; faces.setdefault(materials[j // each % len(materials)] if isinstance(materials, (list, tuple)) else materials, []).append(q)
    for material, f in faces.items(): used = sorted({i for q in f for i in q}); at = {i: k for k, i in enumerate(used)}; m.mesh(material, points[used], [[at[i] for i in q] for q in f], sym=False, **{'smooth': 80, **k}); facing(m)


def crate(m, at, size, turn=0., tilt=(0, 0), rows=3, lid=5, post=.06, mats=('wood', 'plank'), bevel=.006, iron=False, part=0):
    """A wooden crate: boards on a dark core, a frame of battens, iron on the upper corners."""
    x, y, z = size; f = frame(at, (*tilt, turn)); box = lambda mat, s, p, turn=(0, 0, 0), **k: m.box(mat, s, part=part, sym=False, **f(p, turn), **k); box('dark', (x - .06, y - .06, z - .05), (0, 0, z / 2)); h = (z - .02) / rows
    for i in range(rows):
        for s in (-1, 1): box(mats[1], (x - .03, .02, h - .014), (0, s * (y / 2 - .022), .01 + (i + .5) * h)); box(mats[1], (.02, y - .03, h - .014), (s * (x / 2 - .022), 0, .01 + (i + .5) * h))
    for i in range(lid): w = (x - .02) / lid; box(mats[1], (w - .012, y - .04, .024), ((i + .5) * w - x / 2 + .01, 0, z - .012))
    for sx in (-1, 1):
        for sy in (-1, 1): box(mats[0], (post, post, z), (sx * (x - post) / 2, sy * (y - post) / 2, z / 2), bevel=bevel)
    for s in (-1, 1):
        for q in (post / 2 - .002, z - post / 2 + .006): box(mats[0], (x - 2 * post + .004, post * .7, post), (0, s * (y / 2 - post * .33), q), bevel=bevel); box(mats[0], (post * .7, y - 2 * post + .004, post), (s * (x / 2 - post * .33), 0, q), bevel=bevel)
    if iron:
        for sx in (-1, 1):
            for sy in (-1, 1): box('steel', (post * 1.5, post * 1.5, post * 1.4), (sx * (x / 2 - post * .66), sy * (y / 2 - post * .66), z - post * .5), bevel=.008)
    return f


# ---- things that several buildings share
def strut(m, material, a, b, wide, high, **k):
    """A beam from a to b; `wide` lies level, `high` stands."""
    a, b = V(a), V(b); d = (b - a).normalized(); u = d.cross(V((0, 0, 1)) if abs(d.z) < .98 else V((0, 1, 0))).normalized() * wide / 2; w = u.cross(d).normalized() * high / 2
    m.mesh(material, [p + u * x + w * y for p in (a, b) for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))], [[0, 1, 2, 3], [7, 6, 5, 4]] + [[i, i + 4, (i + 1) % 4 + 4, (i + 1) % 4] for i in range(4)], **k)


def pipe(m, material, path, r=.045, bend=.10, sides=8, collars=(), **k):
    """A pipe with round corners. collars = (run, share of the run): where flanges sit."""
    P = [V(p) for p in path]; out = [P[0]]
    for a, b, c in zip(P, P[1:], P[2:]): d, e = a - b, c - b; s = min(bend, d.length * .45, e.length * .45); d.normalize(); e.normalize(); out += [b + d * s, b + (d + e) * s * .293, b + e * s]
    m.tube(material, out + [P[-1]], r, sides=sides, **{'smooth': 50, **k})
    for i, q in collars: d = (P[i + 1] - P[i]).normalized(); c = P[i].lerp(P[i + 1], q); m.tube('steel', [c - d * .022, c + d * .022], r * 1.55, sides=sides, **k)


def valve(m, at, r=.075, high=.10, material='ochre', **k):
    """A hand wheel on a stem."""
    m.cyl('metal', .018, high, at, sides=6, **k); m.lathe(material, [(r * .7, 0), (r, .008), (r, .026), (r * .7, .032), (r * .55, .012)], V(at) + V((0, 0, high)), sides=10, **k)


def drum(m, material, at, r=.13, high=.34, rot=(0, 0, 0), sides=11, **k):
    """An oil drum with two hoops."""
    q = r * .06; h = high; m.lathe(material, [(r * .98, 0), (r, .01), (r, h * .30), (r + q, h * .33), (r, h * .36), (r, h * .64), (r + q, h * .67), (r, h * .70), (r, h - .012), (r * .97, h), (r * .90, h), (r * .90, h - .018), (0, h - .018)], at, rot=rot, sides=sides, sym=False, smooth=40, **k)


def footing(m, x, y, cut=.3, z=.15, edge='strap', sym=False):
    """The slab a building stands on: worn concrete with a faded line. It carries the shade of what stands on it, so only a building with equal halves may cut it in two (sym=None)."""
    m.plate('concrete', [(x, y - cut), (x - cut, y), (cut - x, y), (-x, y - cut), (-x, cut - y), (cut - x, -y), (x - cut, -y), (x, cut - y)], 0, z, .035, bevel=.022, sym=sym)
    for s in (-1, 1): m.box(edge, (2 * (x - cut) - .24, .045, .008), (0, s * (y - .13), z + .003))
    m.box(edge, (.045, 2 * (y - cut) - .24, .008), (x - .13, 0, z + .003), mirror=True)


def stain(m, at, size, seed=0, material='oil'):
    """A puddle that dried on the ground."""
    r = random.Random(f'{at}{seed}'); a, b, c = (r.uniform(0, 6) for _ in range(3)); ring = [(at[0] + math.cos(t) * size * q, at[1] + math.sin(t) * size * q * .8) for t in np.linspace(0, 2 * math.pi, 20, False) for q in [.82 + .20 * math.sin(2 * t + a) + .13 * math.sin(3 * t + b) + .06 * math.sin(5 * t + c)]]
    m.mesh(material, [(x, y, at[2]) for x, y in ring], [list(range(20))], sym=False); facing(m)


def sheet(m, material, rows, up=(0, 0, 1), **k):
    """An open skin over rows of points; its outside looks towards `up`."""
    n = len(rows[0]); m.mesh(material, [p for row in rows for p in row], [[i * n + j, i * n + j + 1, (i + 1) * n + j + 1, (i + 1) * n + j] for i in range(len(rows) - 1) for j in range(n - 1)], **{'smooth': 50, 'sym': False, **k})
    facing(m, up)


def ribbed(m, material, a, b, c, pitch=.11, depth=.022, up=(0, 0, 1), **k):
    """Corrugated iron with the corner a; a-b runs across the waves, a-c along them."""
    a, b, c = V(a), V(b), V(c); n = (b - a).cross(c - a).normalized(); n = n if n.dot(V(up)) > 0 else -n; count = max(2, round((b - a).length / pitch)) * 2
    sheet(m, material, [[a + (b - a) * (i / count) + (c - a) * q + n * depth * (i % 2) for i in range(count + 1)] for q in (0, 1)], up=n, **{'smooth': 10, **k})


def vault(m, material, f, r, y0, y1, arc=(0, 180), steps=14, pitch=.15, depth=.028, flat=1., **k):
    """A half-round roof of corrugated iron along y in the frame f."""
    count = max(1, round(abs(y1 - y0) / pitch)) * 2; ring = [math.radians(arc[0] + (arc[1] - arc[0]) * i / steps) for i in range(steps + 1)]
    sheet(m, material, [[f.point(math.cos(a) * q, y0 + (y1 - y0) * j / count, math.sin(a) * q * flat) for a in ring] for j in range(count + 1) for q in [r + depth * (j % 2)]], **{'smooth': 30, **k})


def bag(m, at, turn=0., size=(.30, .17, .11), material='bag', seed=0, **k):
    """A sandbag."""
    r = random.Random(f'{at}{seed}'); f = frame(at, (r.uniform(-5, 5), r.uniform(-4, 4), turn)); x, y, z = size
    m.loft(material, [[f.point(u * x, math.copysign(abs(math.cos(a)) ** .7, math.cos(a)) * y / 2 * w * r.uniform(.94, 1.05), math.copysign(abs(math.sin(a)) ** .7, math.sin(a)) * z / 2 * w * r.uniform(.94, 1.05)) for i in range(6) for a in [math.pi * (i + .5) / 3]] for u, w in ((-.52, .45), (-.36, 1.), (.0, 1.06), (.36, 1.), (.52, .45))], sym=False, smooth=75, **k)


def bags(m, path, layers=3, size=(.30, .17, .11), variants=2, seed=0, **k):
    """Sandbags stacked along a line of (x, y, z), every other layer shifted by half a bag."""
    P = [V(p) for p in path]; runs = [(b - a).length for a, b in zip(P, P[1:])]; total = sum(runs); r = random.Random(seed); count = max(1, round(total / size[0])); step = total / count
    for layer in range(layers):
        first = []
        for i in range(count - layer % 2):
            s = (i + .5 + .5 * (layer % 2)) * step; j = 0
            while j < len(runs) - 1 and s > runs[j]: s -= runs[j]; j += 1
            d = P[j + 1] - P[j]; p = P[j] + d * (s / runs[j]) + V((r.uniform(-.012, .012), r.uniform(-.012, .012), (layer + .5) * size[2] * .88)); turn = math.degrees(math.atan2(d.y, d.x)) + r.uniform(-6, 6)
            if len(first) < variants: first.append((m.count(), p, turn)); bag(m, tuple(p), turn, (step * 1.0, *size[1:]), **k)
            else: n, q, t = first[i % variants]; m.repeat(n, at=p - q, rot=(0, 0, turn - t), about=q, last=n + 1)


def tent(m, f, long, wide, eave, ridge, colours, sag=.05, over=.08, wall='canvasdark', gable='canvas', ends=(-1, 1), poles='white', **k):
    """A ridge tent along x in the frame f, one bay per colour; the canvas hangs between the poles."""
    n = len(colours); bay = long / n; h = wide / 2; pitch = (ridge - eave) / h; turn = lambda x, y, z: f.point(x, y, z)
    line = lambda x, lift=0., hang=0.: [turn(x, side * (h + over) * (1 - s), eave - over * pitch + (ridge - eave + over * pitch) * s + lift - .05 * math.sin(math.pi * s) - hang * (.35 + .65 * math.sin(math.pi * min(1, s * .9 + .08)))) for side, steps in ((-1, (0, .34, .68, 1)), (1, (.68, .34, 0))) for s in steps]
    for i, c in enumerate(colours):
        x = -long / 2 + i * bay; sheet(m, c, [line(x + bay * q, hang=sag * 4 * q * (1 - q)) for q in (0, .3, .7, 1)], **k)
        for s in (-1, 1): sheet(m, wall, [[turn(x + bay * q, s * (h - .03 * (1 if 0 < q < 1 else 0)), z) for z in (0, eave + .02)] for q in (0, .5, 1)], up=V(turn(0, s, 0)) - V(turn(0, 0, 0)), **k)
    for i in range(n + 1): x = -long / 2 + i * bay; sheet(m, poles, [line(x + d, lift=.016) for d in (-.024, .024)], **k)
    for s in ends:
        x = s * (long / 2 - .02); face = [(-h, 0), (-h, eave), (0, ridge - .03), (h, eave), (h, 0)]; m.mesh(gable, [turn(x, y, z) for y, z in face], [list(range(5))], sym=False, **k); facing(m, V(turn(s, 0, 0)) - V(turn(0, 0, 0)))


def flag(m, at, high=2.2, size=(.74, .46), turn=0., value=10.):
    """The colour of the owner on a mast; the cloth swings in the wind."""
    x, y, z = at; m.cyl('dark', .07, .07, at, sides=8, bevel=.012, sym=False); m.cyl('white', .026, high, at, r2=.018, sides=7, sym=False); m.lathe('metal', [(.0, .07), (.034, .035), (.0, 0)], (x, y, z + high - .01), sides=7, sym=False)
    p = m.part('flag', 'sway', (x, y, z + high), 0, (0, 0, 1), value); f = frame((x, y, z + high - .05), (0, 0, turn)); n = 6; w, h = size; rings = []
    for i in range(n + 1): q = i / n; u, v, d = .02 + w * q, .075 * math.sin(q * 6.6) * (.25 + q), -.07 * q ** 1.6; rings.append([f.point(u, v + t, d - e * (1 - .10 * q) * h) for t, e in ((-.008, 1), (.008, 1), (.008, 0), (-.008, 0))])
    m.loft('team', rings, part=p, sym=False, smooth=70)


# ---- resources
def resize(m, k):
    """Scales a model that has neither parts nor marks."""
    for q in m.solids:
        q['mesh'].transform(Matrix.Scale(k, 4))
        if q.get('axis'): q['axis'] = tuple(tuple(V(p) * k) for p in q['axis'])
    return m


def rubble(m, material, count, near, far, size, seed, metal=None, every=3):
    """Loose pieces on the ground around the middle."""
    r = random.Random(seed)
    for i in range(count):
        a = i * 137.5 + r.uniform(-25, 25); s = r.uniform(*size); place = lean(a, r.uniform(near, far), s * .24, r.uniform(-30, 30), r.uniform(0, 90))
        if metal and i % every == 0: nugget(m, metal, size=s * .9, corners=9, bevel=0, **place)
        else: rock(m, material, size=(s * 1.4, s, s * .9), corners=4, bevel=0, **place)


def ne_ore_1():
    """A crag that split from top to bottom; the seam of metal wells out of the crack and runs down to the front."""
    m = Old('ne_ore_1', PALETTE, 1)
    # the crag: high at the back, broken off towards the front
    for at, size, rot in (((-.34, .20, .40), (.62, .62, 1.14), (8, -14, 24)), ((.40, .26, .28), (.54, .66, .92), (4, 16, -28)), ((-.54, -.18, .20), (.50, .56, .66), (-10, -18, 50)), ((.56, -.14, .14), (.46, .52, .54), (-8, 22, 14)), ((-.32, -.50, .08), (.44, .40, .40), (-16, -10, 20)), ((.02, .56, .22), (.56, .40, .68), (-20, 4, 8))):
        rock(m, 'ore', at, size, rot)
    # the seam
    for at, s, rot, mat in (((.03, .22, .64), (.40, .42, .66), (10, 6, 20), 'gold'), ((.08, -.04, .46), (.46, .42, .50), (-14, 10, 70), 'gold'), ((-.10, -.18, .32), (.38, .38, .42), (20, -14, 10), 'copper'), ((.16, -.32, .24), (.40, .38, .40), (0, 24, 40), 'gold'), ((-.04, -.50, .13), (.34, .32, .30), (14, 0, 80), 'gold'), ((.26, -.56, .09), (.28, .26, .24), (30, 10, 15), 'gold'), ((.08, .44, .72), (.26, .26, .34), (0, 30, 5), 'copper'),
                            ((-.12, .04, .64), (.24, .24, .32), (30, 0, 50), 'gold'), ((.24, .12, .58), (.26, .24, .30), (0, -30, 10), 'gold'), ((.12, -.70, .05), (.20, .18, .16), (10, 0, 60), 'copper')): nugget(m, mat, at, s, rot)
    # lumps that sit in the rock
    for at, s in (((-.58, .10, .54), .26), ((-.62, .34, .32), .22), ((.62, .14, .42), .26), ((.50, .50, .40), .22), ((-.74, -.18, .24), .22), ((.76, -.10, .20), .22), ((-.48, -.46, .28), .20), ((.46, -.38, .28), .22), ((-.12, .74, .26), .24), ((-.38, .46, .82), .22)): nugget(m, 'gold', at, s, (at[0] * 200, at[1] * 170, at[2] * 400), corners=10)
    rubble(m, 'ore', 14, .70, .86, (.07, .17), 4, 'gold'); return resize(m, .94)


def ne_ore_2():
    """Upright layers of rock with metal between them, like a book that fell open."""
    m = Old('ne_ore_2', PALETTE, 5); f = frame((0, 0, 0), (0, 0, 24))
    for u, thick, pieces in ((-.50, .30, ((-.34, .50, .46), (.16, .60, .62))), (-.14, .32, ((-.52, .46, .56), (-.02, .62, 1.02), (.52, .52, .76))), (.27, .30, ((-.44, .60, .74), (.16, .56, .88), (.60, .40, .46))), (.62, .28, ((-.18, .52, .44), (.32, .52, .52)))):
        for v, l, h in pieces: rock(m, 'ore', size=(thick, l, h + .16), **f((u + h * .14, v, h / 2 - .08), (0, 17 + u * 12, (v * 37 + u * 50) % 12 - 6)))
    for u, thick, pieces in ((-.32, .20, ((-.44, .36, .44), (-.10, .40, .70), (.26, .40, .72), (.56, .30, .44))), (.07, .22, ((-.60, .32, .50), (-.24, .44, .86), (.16, .42, 1.00), (.50, .38, .72), (.80, .22, .32))), (.46, .18, ((-.44, .34, .52), (-.06, .40, .66), (.36, .36, .62), (.66, .24, .30)))):
        for i, (v, l, h) in enumerate(pieces): nugget(m, 'copper' if (i + int(u * 9)) % 4 == 1 else 'gold', size=(thick, l, h + .10), **f((u + h * .14, v, h / 2 - .02), (v * 20, 17 + u * 12, (v * 53) % 16 - 8)))
    for u, v, s in ((.30, -.80, .24), (-.20, -.78, .22), (.04, -.86, .18), (.70, -.52, .20), (-.70, .02, .22), (.88, .18, .20), (-.52, .56, .22), (.30, .92, .18)): nugget(m, 'gold', size=s, **f((u, v, s * .3), (u * 100, v * 80, u * 300)))
    rubble(m, 'ore', 14, .74, .92, (.07, .16), 12, 'gold'); return resize(m, .88)


def ne_ore_3():
    """A boulder that burst in two: a dark shell, full of metal."""
    m = Old('ne_ore_3', PALETTE, 6); r = random.Random(8)
    for s, out, wide in ((1, 24, .14), (-1, 30, .12)):
        half = frame((0, 0, 0), (0, 0, 28 if s > 0 else 208)); f = frame(half.point(0, wide, -.05), (-out, 0, 28 if s > 0 else 208)); planes = [(d, r.uniform(.84, 1.)) for d in sphere(18, r, .25)]
        v, q = carve([((0, -1, 0), .0), ((0, 0, -1), .30)] + planes, weld=.10); m.mesh('ore', v, q, scale=(.80, .66, .74), sym=False, bevel=.016, smooth=32, **f((0, 0, .20)))
        v, q = carve([((0, -1, 0), .04), ((0, 0, -1), .20)] + planes, weld=.12); m.mesh('gold', v, q, scale=(.68, .50, .62), sym=False, bevel=.006, smooth=4, **f((0, 0, .20)))
        for i in range(17):
            a = i * 2.39996; d = math.sqrt((i + .4) / 17); x, z = math.cos(a) * d * .60, math.sin(a) * d * .50; size = r.uniform(.17, .32) * (1.1 - .3 * d)
            if z > -.24: nugget(m, 'copper' if i % 5 == 2 else 'gold', size=(size, size * r.uniform(.8, 1.2), size), corners=10, **f((x, -.02 + r.uniform(0, .03), .24 + z), [r.uniform(0, 90) for _ in range(3)]))
    for at, s in (((.04, -.02, .10), .30), ((.24, .16, .08), .26), ((-.26, -.10, .07), .28), ((.52, .26, .05), .22), ((-.54, -.28, .05), .24), ((-.72, -.20, .03), .15), ((.72, .40, .03), .16)): nugget(m, 'gold', at, s, (at[0] * 300, at[1] * 200, at[0] * 90))
    for at, size, rot in (((-.60, .34, .04), (.36, .30, .28), (0, 14, 20)), ((.62, -.24, .05), (.40, .32, .30), (12, 0, 60)), ((.20, -.76, .03), (.32, .26, .22), (0, 0, 10))): rock(m, 'ore', at, size, rot)
    rubble(m, 'ore', 14, .70, .88, (.07, .16), 21, 'gold'); return resize(m, .90)


def crystals(m, large, small, near, far, seed, flat=1.):
    """Large ones as given (x, y, towards, out, length, radius), small ones all around."""
    for x, y, a, out, l, s in large: spray(m, 'crystal', (x, y, .02), a, out, l, s)
    r = random.Random(seed)
    for i in range(small): a = i * 137.5 + r.uniform(-14, 14); d = r.uniform(near, far); s = r.uniform(.028, .062); spray(m, 'crystal', (math.cos(math.radians(a)) * d, math.sin(math.radians(a)) * d * flat, .05), a + r.uniform(-50, 50), r.uniform(10, 60), s * r.uniform(5, 8), s, sides=5, tips=3)


def ne_crystal_1():
    """One tall leader, companions that grew at its side, a skirt of small ones."""
    m = Old('ne_crystal_1', PALETTE, 2)
    crystals(m, ((.03, .06, 80, 7, 1.66, .185), (.20, .0, 20, 15, 1.22, .135), (-.17, .10, 150, 17, 1.12, .15), (.06, -.16, 285, 20, .92, .14), (.30, -.12, -20, 36, .90, .115), (-.24, -.10, 205, 33, .86, .12), (-.06, .27, 100, 28, .84, .11), (.22, .22, 48, 34, .72, .09), (-.08, -.28, 250, 38, .66, .10), (-.34, .10, 172, 50, .58, .085), (.16, -.30, 300, 46, .56, .08)), 24, .28, .60, 7)
    for at, size, rot in (((.44, .20, .06), (.52, .40, .34), (0, 14, 30)), ((-.40, .30, .07), (.48, .44, .36), (10, -10, -40)), ((-.46, -.20, .05), (.46, .42, .30), (0, -16, 60)), ((.10, -.46, .04), (.56, .38, .30), (-14, 6, 8)), ((.46, -.26, .04), (.38, .36, .26), (0, 18, -30)), ((.04, .50, .05), (.50, .34, .30), (16, 0, 4))): rock(m, 'rockdark', at, size, rot)
    rubble(m, 'rockdark', 10, .62, .78, (.06, .15), 9); return m


def ne_crystal_2():
    """A fan that opens to both sides, wide and low."""
    m = Old('ne_crystal_2', PALETTE, 3)
    crystals(m, ((.0, .04, 100, 6, 1.30, .165), (.14, -.02, 12, 27, 1.26, .15), (-.15, .06, 194, 24, 1.20, .16), (.26, .04, 18, 41, .97, .125), (-.28, .0, 200, 41, .93, .13), (.06, .20, 75, 30, .86, .11), (-.08, -.16, 262, 26, .84, .125), (.16, -.20, 305, 34, .70, .10), (-.22, .20, 140, 40, .70, .10), (.38, .02, 10, 62, .50, .08), (-.40, -.06, 188, 62, .48, .085), (-.22, -.24, 232, 48, .54, .08)), 26, .30, .66, 17, .72)
    for at, size, rot in (((.38, .24, .06), (.60, .38, .32), (0, 10, 20)), ((-.36, .30, .06), (.56, .38, .34), (8, -8, -16)), ((-.44, -.24, .05), (.52, .40, .30), (0, -12, 30)), ((.02, -.38, .05), (.60, .34, .28), (-12, 4, -4)), ((.44, -.24, .05), (.48, .36, .28), (0, 14, -24))): rock(m, 'rockdark', at, size, rot)
    rubble(m, 'rockdark', 11, .60, .80, (.06, .16), 19); return resize(m, .93)


def ne_crystal_3():
    """A giant that snapped: its stump glows where it broke, a piece of it lies in front, one leader still stands behind."""
    m = Old('ne_crystal_3', PALETTE, 4)
    shard(m, 'crystal', (.10, .02, -.02), (.17, -.03, .60), .27, sides=7, broken=((.12, -.36, 1.), (-.62, .30, 1.), (.75, .42, 1.), (.05, 1.1, 1.)), bevel=.010); shard(m, 'crystal', (-.42, -.42, .08), (.26, -.66, .36), .15, sides=6, bevel=.008); shard(m, 'crystal', (.50, -.58, .07), (.76, -.42, .09), .085, sides=5, tips=3)
    crystals(m, ((-.24, .22, 118, 13, 1.42, .17), (-.36, .02, 176, 34, .92, .125), (.10, .36, 82, 24, 1.0, .125), (.40, .20, 24, 36, .92, .12), (-.10, .40, 128, 40, .72, .095), (.46, -.06, -14, 48, .66, .10), (-.40, -.18, 205, 52, .58, .09), (.30, .38, 56, 50, .60, .08), (-.16, -.20, 214, 26, .56, .09), (.30, -.24, 300, 30, .48, .08)), 26, .28, .64, 23)
    for at, size, rot in (((.46, .30, .07), (.50, .46, .34), (0, 16, 40)), ((-.46, .34, .06), (.50, .40, .34), (8, -12, -30)), ((-.52, -.12, .04), (.40, .44, .28), (0, -14, 10)), ((.52, -.22, .05), (.42, .40, .28), (-8, 10, 30)), ((-.02, .58, .05), (.52, .32, .30), (14, 0, -8)), ((.04, -.42, .02), (.52, .34, .20), (-6, 0, 4))): rock(m, 'rockdark', at, size, rot)
    rubble(m, 'rockdark', 9, .62, .78, (.06, .15), 29); return resize(m, .89)


def ne_crate():
    """A crate that came down on a parachute, with a light that says: take me."""
    m = Old('ne_crate', PALETTE, 7); x, y, z = .68, .68, .60; f = crate(m, (.10, .10, 0), (x, y, z), 14, rows=3, lid=5, post=.085, iron=True); box = lambda mat, s, p, **k: m.box(mat, s, sym=False, **f(p), **k)
    for u in (-.15, .15):
        box('strap', (.07, y + .03, .012), (u, 0, z + .012), bevel=.003)
        for s in (-1, 1): box('strap', (.07, .012, z), (u, s * (y / 2 + .010), z / 2 + .012), bevel=.003)
        box('steel', (.10, .07, .024), (u, .20, z + .022), bevel=.004)
    m.cyl('dark', .075, .05, f.point(0, .10, z + .004), sides=10, bevel=.01, sym=False); m.lathe('signal', [(.050, 0), (.050, .035), (.034, .066), (0, .078)], f.point(0, .10, z + .05), sides=8, sym=False, smooth=60)
    places = [[(-.20 + math.cos(a) * q * w, -.20 + math.sin(a) * q * w) for a in np.linspace(0, 2 * math.pi, 32, False) for w in [.50 + .035 * math.cos(a * 8) + .07 * math.sin(a * 2 + 2.2) + .05 * math.sin(a * 3)]] for q in np.linspace(.05, 1, 9)]
    cloth(m, ('cloth', 'clothred'), places, 0, weight=13., folds=(8, .022), each=4, wrap=True); m.mark('lamp', f.point(0, .10, z + .30)); return m


# ---- buildings
def ne_derrick():
    """A pump jack. The beam nods; its tail lifts a slotted yoke in which the pin of the crank runs, the rod below the head goes up and down in the well."""
    m = Old('ne_derrick', PALETTE, 11); footing(m, 1.6, 1.6, .34); P = V((0, -.05, 2.26)); R, L, A = 1.30, 1.22, 13.; r = L * math.sin(math.radians(A)); C = V((0, -1.02, 1.0)); arc = lambda q, a: (P.y + q * math.cos(math.radians(a)), P.z + q * math.sin(math.radians(a)))
    # skid and post
    m.box('steel', (.11, 2.62, .12), (.44, -.24, .21), mirror=True, bevel=.012)
    for y in (-1.46, -.62, .46, 1.0): m.box('steel', (.86, .10, .10), (0, y, .20), bevel=.012)
    for y0, y1 in ((.50, .06), (-.56, -.16)): strut(m, 'ochre', (.47, y0, .24), (.15, y1, P.z - .10), .13, .11, mirror=True, bevel=.012)
    for z, x, y in ((.92, .345, .345), (1.52, .245, .205)): strut(m, 'ochre', (x, y, z), (x, -y - .09, z), .07, .07, mirror=True, bevel=.008); m.box('ochre', (2 * x, .07, .07), (0, y, z), bevel=.008)
    strut(m, 'steel', (.42, .43, .36), (.36, -.36, .86), .045, .045, mirror=True); strut(m, 'steel', (.32, .31, .98), (.26, -.24, 1.48), .04, .04, mirror=True)
    m.box('dark', (.46, .40, .10), (0, P.y, P.z - .12), bevel=.015); m.box('ochre', (.09, .26, .20), (.20, P.y, P.z), mirror=True, bevel=.015, taper=(0, .06)); m.cyl('metal', .055, .62, (-.31, P.y, P.z), axis='x', sides=10, bevel=.01)
    # beam and head
    b = m.part('beam', 'sway', P, 0, (1, 0, 0), A); z = P.z + .19; m.box('ochre', (.26, 2.32, .05), (0, -.25, z + .14), part=b, bevel=.010); m.box('ochre', (.10, 2.28, .26), (0, -.25, z), part=b); m.box('ochre', (.26, 2.32, .05), (0, -.25, z - .14), part=b, bevel=.010)
    for y in (-1.10, -.70, -.32, .22, .56): m.box('ochre', (.23, .035, .24), (0, y, z), part=b)
    m.box('dark', (.34, .44, .05), (0, P.y, z + .175), part=b, bevel=.012); m.bolts('metal', [(.12, P.y + d, z + .20) for d in (-.16, 0, .16)], .022, mirror=True, part=b)
    m.prism('team', [arc(R - .02, a) for a in range(-32, 41, 9)] + [(.86, P.z + .82), (.78, P.z + .40), (.78, P.z - .02), (.90, P.z - .56)], .125, part=b, bevel=.020); m.prism('team', [arc(R + .030, a) for a in range(-34, 43, 7)] + [arc(R - .03, a) for a in range(42, -35, -7)], .165, part=b, bevel=.008); m.prism('dark', [arc(R + .038, a) for a in range(-32, 41, 9)] + [arc(R, a) for a in range(40, -33, -9)], .10, part=b)
    m.box('steel', (.30, .13, .52), (0, .84, z + .02), part=b, bevel=.015); m.box('white', (.262, .10, .34), (0, 1.02, P.z + .14), part=b, bevel=.01)
    # yoke behind, crank in it
    y = P.y - L; k = m.part('yoke', 'sway', (0, y, P.z), b, (1, 0, 0), -A); m.box('dark', (.12, .20, .30), (0, y, z - .08), part=b, bevel=.015); m.cyl('metal', .055, .94, (-.47, y, P.z), axis='x', sides=10, part=k, bevel=.01); e = r + .075
    for q in (-e, e): strut(m, 'white', (.42, y + .03 * (1 if q > 0 else -1), P.z), (.42, C.y + q * .92, C.z + .04), .055, .085, mirror=True, part=k, bevel=.010); m.box('white', (.06, .07, .22), (.42, C.y + q, C.z), mirror=True, part=k, bevel=.010)
    for d in (-.085, .085): m.box('white', (.06, 2 * e, .055), (.42, C.y, C.z + d), mirror=True, part=k, bevel=.010)
    s = m.part('crank', 'spin', C, 0, (1, 0, 0), .35); m.cyl('metal', .065, .70, (-.35, C.y, C.z), axis='x', sides=10, part=s); m.cyl('metal', .045, .17, (.30, C.y - r, C.z), axis='x', sides=8, part=s, mirror=True)
    half = [(C.y + .47 * math.cos(math.radians(a)), C.z + .47 * math.sin(math.radians(a))) for a in range(-78, 79, 13)]; m.prism('team', half + [(C.y - .02, C.z + .30), (C.y - .02, C.z - .30)], .055, x=.29, part=s, mirror=True, bevel=.014); m.prism('dark', [(C.y - r - .08, C.z - .07), (C.y - r - .08, C.z + .07), (C.y + .16, C.z + .13), (C.y + .16, C.z - .13)], .05, x=.29, part=s, mirror=True, bevel=.012)
    # gear and motor
    m.box('concrete', (.44, .66, .22), (0, C.y, .36), bevel=.02); m.prism('dark', [(-1.33, .46), (-.70, .46), (-.68, .92), (-.80, 1.17), (-1.22, 1.17), (-1.36, .92)], .17, bevel=.022); m.box('steel', (.36, .06, .06), (0, C.y, 1.17), bevel=.01); m.cyl('teal', .16, .42, (0, -.48, .44), axis='y', sides=12, bevel=.02); m.box('dark', (.20, .30, .14), (0, -.26, .30), bevel=.01); m.box('teal', (.14, .16, .12), (0, -.24, .63), bevel=.012)
    # rod and well
    w = P.y + R + .055; q = m.part('rod', 'sway', (0, P.y + R, P.z), b, (1, 0, 0), -A); m.cyl('dark', .017, .98, (.075, w, 1.40), sides=6, part=q, mirror=True); m.box('ochre', (.28, .10, .08), (0, w, 1.39), part=q, bevel=.012); m.cyl('metal', .026, .95, (0, w, .46), sides=8, part=q)
    m.lathe('dark', [(.20, 0), (.20, .06), (.11, .07), (.11, .26), (.16, .27), (.16, .33), (.10, .34), (.10, .52), (.15, .53), (.15, .59), (.075, .60), (.075, .76), (.055, .80)], (0, w, .15), sides=12); m.cyl('metal', .055, .26, (.06, w, .56), axis='x', sides=8, mirror=True); valve(m, (.24, w, .60), .08, .08, mirror=True)
    # tank with the owner's roof
    x, y = -1.02, -.30; m.cyl('concrete', .53, .06, (x, y, .15), sides=20, bevel=.015, sym=False); m.lathe('tealround', [(.46, 0), (.46, .36), (.48, .37), (.48, .42), (.46, .43), (.46, .80), (.48, .81), (.48, .86), (.46, .87), (.46, 1.20), (.50, 1.21), (.50, 1.26), (.46, 1.27)], (x, y, .20), sides=20, sym=False, smooth=30)
    m.lathe('team', [(.455, .425), (.468, .435), (.468, .795), (.455, .805)], (x, y, .20), sides=20, sym=False, smooth=30); m.lathe('team', [(.455, 0), (.12, .11), (0, .11)], (x, y, 1.465), sides=20, sym=False, smooth=20); m.cyl('dark', .10, .06, (x, y, 1.56), sides=10, bevel=.015, sym=False); m.cyl('metal', .04, .16, (x + .22, y - .16, 1.50), sides=8, sym=False)
    for d in (-.10, .10): strut(m, 'steel', (x + d, y + .53, .18), (x + d, y + .53, 1.62), .035, .035, sym=False)
    for i in range(6): m.box('steel', (.20, .03, .03), (x, y + .53, .34 + i * .21), sym=False)
    # separator, pipes, flare
    m.lathe('whiteround', [(0, 0), (.13, .015), (.21, .07), (.235, .15), (.235, .98), (.21, 1.06), (.13, 1.115), (0, 1.13)], (1.06, -.52, .58), axis='y', sides=16, sym=False, smooth=40); m.lathe('team', [(.238, 0), (.244, .006), (.244, .254), (.238, .26)], (1.06, -.09, .58), axis='y', sides=16, sym=False)
    for y in (-.30, .36): m.box('dark', (.40, .10, .30), (1.06, y, .29), bevel=.012, taper=(-.03, 0), sym=False)
    m.cyl('dark', .07, .10, (1.06, .30, .80), sides=10, bevel=.01, sym=False); valve(m, (1.06, -.26, .80), .085, .07, sym=False)
    pipe(m, 'steel', [(.30, w, .56), (.68, w, .56), (.68, w, .26), (1.06, w, .26), (1.06, .80, .26), (1.06, .80, .58), (1.06, .55, .58)], .05, collars=((0, .5), (3, .5)), sym=False); pipe(m, 'steel', [(1.06, -.50, .58), (1.06, -.74, .58), (1.06, -.74, .24), (.62, -.74, .24), (.62, .78, .24), (-1.02, .78, .24), (-1.02, .78, .42), (-1.02, .10, .42)], .045, collars=((4, .3), (5, .8)), sym=False)
    x, y = 1.24, -1.24; pipe(m, 'steel', [(1.06, -.30, .28), (1.24, -.60, .28), (x, y + .02, .28)], .045, sym=False); m.box('concrete', (.40, .40, .16), (x, y, .22), bevel=.02, sym=False); m.lathe('rust', [(.075, 0), (.075, .9), (.095, .91), (.095, .97), (.065, .98), (.065, 2.10), (.12, 2.16), (.12, 2.36), (.09, 2.38)], (x, y, .28), sides=10, sym=False); m.cyl('flame', .085, .02, (x, y, 2.645), sides=10, sym=False)
    for a in (45, 135, 225, 315): c, n = math.cos(math.radians(a)), math.sin(math.radians(a)); strut(m, 'rust', (x + c * .22, y + n * .22, .28), (x + c * .06, y + n * .06, 1.20), .035, .035, sym=False)
    m.mark('chimney', (x, y, 2.75))
    # odds and ends
    for px, py, mat in ((-1.28, 1.02, 'ochre'), (-.98, 1.20, 'rust'), (-1.30, 1.31, 'tealround')): drum(m, mat, (px, py, .15))
    m.box('white', (.34, .24, .52), (1.26, 1.24, .41), bevel=.018, sym=False); m.box('team', (.38, .28, .05), (1.26, 1.24, .69), bevel=.012, sym=False); m.box('dark', (.24, .02, .34), (1.26, 1.365, .42), sym=False); m.box('glow', (.10, .02, .05), (1.26, 1.375, .56), sym=False)
    stain(m, (.32, 1.02, .154), .24); stain(m, (-.62, -1.24, .154), .26); stain(m, (-.92, .92, .154), .20); flag(m, (-1.34, -1.30, .15), 2.45, turn=20)
    m.mark('smoke', (0, -1.0, 1.2)); m.mark('smoke', (-1.0, -.3, 1.5)); m.mark('lamp', (1.26, 1.6, .5)); return m


def cross(m, f, size=.8, wide=.27, rim=.05, thick=.018):
    """The green cross of the helpers, on a light sheet; f looks up from the surface."""
    box = lambda mat, sx, sy, z, t: m.box(mat, (sx, sy, t), sym=False, **f((0, 0, z)))
    box('white', size + 2 * rim, wide + 2 * rim, thick / 2, thick); box('white', wide + 2 * rim, size + 2 * rim, thick / 2, thick); box('green', size, wide, thick * 1.2, thick); box('green', wide, size, thick * 1.2 + .001, thick)


def ne_hospital():
    """A field hospital: a long tent across the back, a small one in front, a round landing light for whoever flies the wounded in."""
    m = Old('ne_hospital', PALETTE, 12); footing(m, 1.8, 1.8, .3); z = .15
    big = frame((0, -.80, z)); tent(m, big, 3.12, 1.44, .60, 1.42, ('team', 'canvas', 'canvas', 'canvas', 'canvas', 'team'))
    for s in (1, -1): cross(m, frame(big.point(0, s * .425, .995), (-s * 47.5, 0, 0)), .78, .26, .045)
    small = frame((-.94, .80, z), (0, 0, 90)); tent(m, small, 1.44, 1.14, .54, 1.16, ('canvas', 'canvas', 'team'), sag=.04); cross(m, frame(small.point(-.24, -.31, .875), (47, 0, 90)), .48, .16, .035)
    # doors: the small tent stands open, the long one has a porch
    door = lambda f, points, mat, up: sheet(m, mat, [[f.point(*p) for p in points[:2]], [f.point(*p) for p in points[2:]]], up=up)
    door(small, ((.712, -.22, 0), (.712, .22, 0), (.712, -.13, .74), (.712, .13, .74)), 'dark', (0, 1, 0)); door(small, ((.716, -.10, .30), (.716, .10, .30), (.716, -.10, .56), (.716, .10, .56)), 'glow', (0, 1, 0))
    for q in (-1, 1): m.hull('canvas', [small.point(*p) for p in ((.72, q * .13, .76), (.72, q * .20, .76), (.80, q * .40, .0), (.72, q * .24, .0), (.76, q * .27, .34), (.72, q * .20, .34))], sym=False, smooth=50)
    m.box('dark', (.50, .04, .56), (.72, -.075, z + .28), sym=False); m.box('glow', (.34, .02, .10), (.72, -.05, z + .46), sym=False); sheet(m, 'team', [[(.42 + .60 * u, y, h - .05 * math.sin(math.pi * u) * (1 if 0 < v < 1 else .4)) for u in (0, .25, .5, .75, 1)] for v, y, h in ((0, -.06, z + .74), (.5, .20, z + .66), (1, .46, z + .60))])
    for x in (.44, 1.0): m.cyl('white', .022, .60, (x, .44, z), sides=6, sym=False)
    for x in (-.30, 1.32): m.box('white', (.34, .035, .26), (x, -.07, z + .34), bevel=.01, sym=False); m.box('glass', (.26, .02, .18), (x, -.05, z + .34), sym=False)
    # landing light
    x, y = .88, .98; m.cyl('concrete', .70, .05, (x, y, z), sides=28, bevel=.015, sym=False); band(m, 'white', (x, y, z + .05), .50, .60, 28); m.cyl('team', .44, .012, (x, y, z + .05), sides=24, sym=False); band(m, 'white', (x, y, z + .062), .13, .20, 18, .004)
    for i in range(8): a = math.radians(i * 45 + 22.5); c = (x + math.cos(a) * .665, y + math.sin(a) * .665); m.box('dark', (.09, .09, .05), (*c, z + .07), rot=(0, 0, i * 45 + 22.5), bevel=.010, sym=False); m.box('signal', (.055, .055, .03), (*c, z + .10), rot=(0, 0, i * 45 + 22.5), sym=False)
    # beacon
    x, y = 1.58, .10; m.box('concrete', (.26, .26, .08), (x, y, z + .04), bevel=.015, sym=False); m.cyl('white', .035, 1.62, (x, y, z), r2=.026, sides=8, sym=False); m.cyl('dark', .085, .07, (x, y, z + 1.60), sides=10, bevel=.012, sym=False); p = m.part('beacon', 'spin', (x, y, z + 1.68), value=.4)
    m.cyl('signal', .055, .12, (x, y, z + 1.67), sides=8, part=p, sym=False); m.box('dark', (.15, .035, .13), (x, y - .05, z + 1.735), part=p, sym=False, bevel=.008); m.cyl('dark', .075, .025, (x, y, z + 1.79), sides=10, part=p, sym=False, bevel=.006)
    # stores: stretcher, bottles, boxes, generator, sandbags along the canvas
    for q in (-.27, .27): m.box('dark', (.24, .04, .20), (-.02, 1.16 + q, z + .10), sym=False)
    for q in (-.12, .12): m.box('wood', (.03, .82, .03), (-.02 + q, 1.16, z + .21), sym=False)
    m.box('canvas', (.23, .66, .05), (-.02, 1.16, z + .23), bevel=.015, sym=False); m.box('green', (.24, .34, .035), (-.02, 1.06, z + .262), bevel=.012, sym=False); m.box('canvasdark', (.18, .12, .05), (-.02, 1.42, z + .27), bevel=.015, sym=False)
    for i, c in enumerate(('green', 'whiteround', 'green', 'whiteround')): m.lathe(c, [(.058, 0), (.058, .40), (.040, .45), (.018, .47), (.018, .50)], (-.24 + (i % 2) * .125, .28 + (i // 2) * .125, z), sides=9, sym=False, smooth=50)
    for at, size, t in (((-.10, .58, z), (.26, .22, .20), 6), ((-.12, .60, z + .20), (.22, .18, .15), -14)): m.box('white', size, V(at) + V((0, 0, size[2] / 2)), rot=(0, 0, t), bevel=.014, sym=False); m.box('green', (size[0] * .5, size[0] * .16, .008), V(at) + V((0, 0, size[2] + .002)), rot=(0, 0, t), sym=False); m.box('green', (size[0] * .16, size[0] * .5, .008), V(at) + V((0, 0, size[2] + .003)), rot=(0, 0, t), sym=False)
    m.box('teal', (.30, .44, .34), (1.60, -.32 + .74, z + .17), bevel=.02, sym=False); m.slats('dark', (.22, .30, .03), (1.60, .42, z + .355), 5, sym=False)
    bags(m, [(-1.60, .16, z), (-1.60, 1.44, z)], 2, seed=1); bags(m, [(-.10, -.02, z), (.38, -.02, z)], 1, seed=2); bags(m, [(1.10, -.02, z), (1.46, -.02, z)], 1, seed=3)
    flag(m, (-1.66, .02, z), 2.05, (.66, .42), turn=-62); m.mark('smoke', (-.6, -.8, 1.4)); m.mark('smoke', (.9, -.9, 1.4)); m.mark('lamp', (.88, .98, .4)); m.mark('lamp', (-.94, 1.75, .5)); return m


def octagon(r, c=.52):
    return [(r, r * c), (r * c, r), (-r * c, r), (-r, r * c), (-r, -r * c), (-r * c, -r), (r * c, -r), (r, -r * c)]


def ne_bunker():
    """A pillbox of cast concrete: sloping walls, a stepped opening with a gun on every side, a steel cupola on top, sandbags in the corners."""
    m = Old('ne_bunker', PALETTE, 13); z = .12; m.plate('concrete', octagon(1.40, .62), 0, z, .03, bevel=.02)
    m.plate('cast', octagon(1.17, .50), z, .50, .15, bevel=.03); m.plate('dark', octagon(.80), .48, .86); m.plate('cast', octagon(.97, .50), .82, 1.02, .09, bevel=.035)
    # one side, four times: pier, opening, gun, painted roof
    first = m.count()
    for s in (-1, 1): m.hull('cast', [(s * x, y, q) for x, y, q in ((.36, .74, .46), (.50, 1.06, .46), (.72, .84, .46), (.60, .62, .46), (.30, .74, .84), (.47, .985, .84), (.70, .76, .84), (.58, .60, .84))], bevel=.02, sym=False)
    m.hull('concrete', [(s * x, y, q) for s in (-1, 1) for x, y, q in ((.52, 1.10, .30), (.50, 1.25, .30), (.52, 1.10, .52), (.50, 1.22, .47), (.34, .76, .57), (.34, .76, .40))], bevel=.018, sym=False)
    m.hull('concrete', [(s * x, y, q) for s in (-1, 1) for x, y, q in ((.40, .98, .82), (.40, 1.04, .84), (.38, 1.02, .93), (.38, .86, .99), (.38, .86, .82))], bevel=.014, sym=False)
    m.box('steel', (.40, .05, .24), (0, .82, .69), rot=(-10, 0, 0), bevel=.012, sym=False); m.box('dark', (.24, .06, .15), (0, .845, .69), rot=(-10, 0, 0), sym=False); m.box('dark', (.15, .24, .15), (0, .90, .70), bevel=.02, sym=False)
    m.hull('team', [(s * x, y, q) for s in (-1, 1) for x, y, q in ((.40, .80, 1.018), (.27, .54, 1.02), (.40, .80, 1.042), (.27, .54, 1.048))], bevel=.006, sym=False)
    m.repeat(first, turns=(90, 180, 270))
    k = m.count()
    for i, (a, aim) in enumerate(((0, (0, 1, 0)), (-90, (1, 0, 0)), (180, (0, -1, 0)), (90, (-1, 0, 0)))):  # recoil runs along y only, so the guns on the left and on the right stand still
        g = m.part(f'gun{i}', 'gun', (aim[0] * .90, aim[1] * .90, .705), 0, tuple(V(aim).cross(V((0, 0, 1)))), .07 * aim[1])
        if i: m.repeat(k, rot=(0, 0, a), part=g, last=k + 1)
        else: m.lathe('gun', [(.062, 0), (.062, .17), (.045, .18), (.045, .36), (.066, .37), (.066, .48), (.036, .48)], (0, .96, .705), axis='y', sides=9, sym=False, part=g)
        m.mark('muzzle', (aim[0] * 1.46, aim[1] * 1.46, .705), g, aim)
    for a in (45, 135, 225, 315): m.tube('steel', [frame((0, 0, 0), (0, 0, a)).point(*q) for q in ((.80, -.07, 1.0), (.80, -.07, 1.06), (.80, .07, 1.06), (.80, .07, 1.0))], .016, sides=5, sym=False)
    first = m.count(); c = lambda a, q: (math.cos(math.radians(a)) * q, math.sin(math.radians(a)) * q, z); bags(m, [c(26, 1.27), c(36, 1.27), c(45, 1.26), c(54, 1.27), c(64, 1.27)], 3, (.29, .19, .125), 2, 5); m.repeat(first, turns=(90, 180, 270))
    # cupola
    m.cyl('concrete', .50, .07, (0, 0, 1.01), sides=20, bevel=.02); m.lathe('team', [(.40, 0), (.40, .10), (.36, .20), (.27, .275), (.15, .315), (0, .325)], (0, 0, 1.07), sides=20, smooth=50); m.lathe('steel', [(.43, 0), (.43, .05), (.40, .065)], (0, 0, 1.07), sides=20)
    for a in range(0, 360, 60): m.box('dark', (.15, .05, .045), **frame((0, 0, 1.165), (0, 0, a + 30))((0, .388, 0), (14, 0, 0)), sym=False); m.box('steel', (.20, .03, .02), **frame((0, 0, 1.20), (0, 0, a + 30))((0, .39, 0), (14, 0, 0)), sym=False)
    first = m.count(); m.tube('steel', [(0, .415, 1.08), (0, .412, 1.17), (0, .375, 1.27), (0, .28, 1.35), (0, .12, 1.39)], .022, sides=5, sym=False); m.repeat(first, turns=(60, 120, 180, 240, 300), last=first + 1)
    m.cyl('steel', .15, .035, (0, 0, 1.375), sides=14, bevel=.012); m.box('metal', (.05, .14, .02), (0, 0, 1.415), bevel=.005)
    m.cyl('dark', .045, .12, (.62, -.42, .99), sides=8, sym=False); m.lathe('steel', [(.09, 0), (.09, .03), (.05, .065), (0, .07)], (.62, -.42, 1.09), sides=10, sym=False)
    m.mark('smoke', (.3, .3, 1.3)); m.mark('smoke', (-.5, -.4, 1.1)); flag(m, (-.66, -.58, 1.0), 1.15, (.60, .38), turn=150); return m


def band(m, material, at, r0, r1, sides=24, thick=.008, **k):
    """A flat painted ring on the ground, r0 inside, r1 outside."""
    x, y, z = at; ring = [(math.cos(2 * math.pi * i / sides), math.sin(2 * math.pi * i / sides)) for i in range(sides + 1)]
    sheet(m, material, [[(x + c * r, y + s * r, z + h) for c, s in ring] for r, h in ((r1, 0), (r1, thick), (r0, thick), (r0, 0))], **{'smooth': 20, **k})


def hazard(m, a, b, wide=.09, z=.0, step=.17, **k):
    """A yellow band with dark slants from a to b."""
    a, b = V((*a, z)), V((*b, z)); d = (b - a).normalized(); n = V((-d.y, d.x, 0)) * wide / 2; count = max(1, int((b - a).length / step)); step = (b - a).length / count
    m.hull('strap', [p + q + V((0, 0, h)) for p in (a, b) for q in (n, -n) for h in (0, .008)], **k)
    for i in range(count): p = a + d * step * (i + .25); m.mesh('dark', [p - n + V((0, 0, .0095)), p - n + d * step * .42 + V((0, 0, .0095)), p + n + d * step * .72 + V((0, 0, .0095)), p + n + d * step * .30 + V((0, 0, .0095))], [[0, 1, 2, 3]], sym=False, **{q: w for q, w in k.items() if q in ('part', 'mirror')}); facing(m)


def tyre(m, at, r=.24, wide=.15, rot=(0, 0, 0), rim=None, sides=16, **k):
    """A tyre lying flat (turn it with rot); rim = material of the wheel in it."""
    m.lathe('rubber', [(r * .58, wide * .12), (r * .74, .0), (r * .95, .0), (r, wide * .2), (r, wide * .8), (r * .95, wide), (r * .74, wide), (r * .58, wide * .88)] + ([] if rim else [(r * .56, wide * .5)]), at, rot=rot, sides=sides, sym=False, smooth=40, **k)
    if rim: m.lathe(rim, [(r * .60, wide * .75), (r * .30, wide * .55), (r * .26, wide * .80), (0, wide * .80)], at, rot=rot, sides=10, sym=False, smooth=20, **k)


def gear(m, material, at, r, wide, teeth=14, rot=(0, 0, 0), hole=.35, **k):
    """A toothed wheel, axis z."""
    f = frame(at, rot); ring = [(math.cos(math.radians((i + d) * 360 / teeth)) * q, math.sin(math.radians((i + d) * 360 / teeth)) * q) for i in range(teeth) for d, q in ((-.30, r * .84), (-.17, r), (.17, r), (.30, r * .84))]
    m.mesh(material, [f.point(x, y, z) for z in (0, wide) for x, y in ring], [list(range(len(ring)))[::-1], list(range(len(ring), 2 * len(ring)))] + [[i, (i + 1) % len(ring), (i + 1) % len(ring) + len(ring), i + len(ring)] for i in range(len(ring))], sym=False, **k)
    m.cyl('dark', r * hole, wide + .012, sides=12, sym=False, **f(), **k); m.cyl('metal', r * hole * .5, wide + .05, sides=8, sym=False, **f(), **k)


def ne_depot():
    """A repair yard: an open floor with a lit pit, a crane that runs over it on rails, a lean-to full of parts behind."""
    m = Old('ne_depot', PALETTE, 14); footing(m, 1.9, 1.9, .3, sym=None); z = .15
    # work floor
    for x in (-.80, .80):
        for y in (-.42, .28, .98): m.box('steel', (.74, .67, .05), (x, y, z + .025), bevel=.010, sym=False)
    for y in (-.62, 1.18): m.box('steel', (.80, .28, .05), (0, y, z + .025), bevel=.010)
    m.box('dark', (.62, 1.46, .006), (0, .28, z + .004)); m.box('glow', (.035, 1.16, .02), (.27, .28, z + .014), mirror=True)
    for y in (-.16, .28, .72): m.box('dark', (.56, .05, .03), (0, y, z + .03))
    hazard(m, (-1.22, 1.38), (1.22, 1.38), .10, z + .002); hazard(m, (1.24, -.72), (1.24, 1.32), .08, z + .002, mirror=True)
    # rails and crane
    m.box('metal', (.06, 3.40, .06), (1.56, 0, z + .05), mirror=True, bevel=.008)
    for i in range(9): m.box('dark', (.24, .10, .035), (1.56, -1.60 + i * .40, z + .015), mirror=True)
    for y in (-1.70, 1.70): m.box('strap', (.16, .06, .14), (1.56, y, z + .09), mirror=True, bevel=.012)
    g = m.part('crane', 'pump', (0, -.36, 1.0), axis=(0, 1, 0), value=.55); y0 = -.36
    m.box('ochre', (.15, .92, .12), (1.56, y0, z + .20), mirror=True, part=g, bevel=.016); m.box('dark', (.17, .22, .13), (1.56, y0 - .33, z + .14), mirror=True, part=g, bevel=.02); m.box('dark', (.17, .22, .13), (1.56, y0 + .33, z + .14), mirror=True, part=g, bevel=.02)
    for q in (-1, 1): strut(m, 'ochre', (1.56, y0 + q * .36, z + .24), (1.52, y0 + q * .11, 1.88), .12, .10, mirror=True, part=g, bevel=.012)
    for h, q in ((.85, .26), (1.35, .185)): m.box('ochre', (.07, 2 * q + .02, .07), (1.548, y0, h), mirror=True, part=g, bevel=.008)
    m.box('ochre', (3.36, .30, .24), (0, y0, 1.97), part=g, bevel=.018); m.box('dark', (3.30, .38, .035), (0, y0, 1.86), part=g, bevel=.008); m.box('team', (2.10, .245, .02), (0, y0, 2.097), part=g, bevel=.006)
    for x in (1.14, 1.32, 1.50): m.mesh('dark', [(x - .05, y0 - .14, 2.093), (x + .03, y0 - .14, 2.093), (x + .09, y0 + .14, 2.093), (x + .01, y0 + .14, 2.093)], [[0, 1, 2, 3]], mirror=True, part=g); facing(m)
    x = .42; m.box('dark', (.46, .48, .09), (x, y0, 2.14), part=g, bevel=.014, sym=False); m.cyl('metal', .10, .34, (x - .17, y0, 2.24), axis='x', sides=12, part=g, bevel=.012, sym=False); m.box('white', (.14, .30, .16), (x + .15, y0 - .04, 2.25), part=g, bevel=.014, sym=False)
    for q in (-.05, .05): m.cyl('dark', .016, .80, (x + q, y0, 1.30), sides=5, part=g, sym=False)
    m.box('strap', (.18, .13, .17), (x, y0, 1.26), part=g, bevel=.02, sym=False); m.tube('metal', [(x, y0, 1.18), (x, y0, 1.10), (x + .055, y0, 1.05), (x + .02, y0, .995), (x - .045, y0, 1.02)], [.026, .026, .024, .020, .010], sides=6, part=g, sym=False)
    m.box('team', (.40, .42, .06), (-1.12, y0 + .12, 1.80), part=g, bevel=.012, sym=False); m.box('glass', (.32, .34, .26), (-1.12, y0 + .13, 1.65), part=g, sym=False, taper=(-.01, -.01)); m.box('white', (.36, .38, .14), (-1.12, y0 + .12, 1.46), part=g, bevel=.012, sym=False)
    # lean-to
    m.box('dark', (2.64, .05, 1.20), (0, -1.74, z + .60)); [ribbed(m, mat, (x, -1.77, z), (x + w, -1.77, z), (x, -1.77, z + h), .115, .022, up=(0, -1, 0)) for x, w, h, mat in ((-1.32, .70, 1.22, 'oldteal'), (-.62, .58, 1.18, 'rust'), (-.04, .70, 1.22, 'oldteal'), (.66, .66, 1.20, 'oldwhite'))]; m.box('canvasdark', (.05, .74, 1.10), (1.32, -1.38, z + .55), mirror=True)
    for x in (.0, .66, 1.32): m.box('wood', (.07, .07, 1.02), (x, -1.02, z + .51), mirror=x > 0, bevel=.008)
    m.box('wood', (2.76, .07, .09), (0, -1.02, z + 1.02), bevel=.008)
    for i, (mat, lift) in enumerate((('team', 0), ('teal', .012), ('team', 0), ('rust', .014), ('team', 0))): x = -1.42 + i * .568; ribbed(m, mat, (x, -1.86, z + 1.36 + lift), (x + .58, -1.86, z + 1.36 + lift), (x, -.90, z + 1.06 + lift), .115, .024)
    m.box('wood', (2.40, .30, .05), (0, -1.36, z + .48), bevel=.008); m.box('dark', (2.30, .26, .10), (0, -1.36, z + .08)); m.box('glow', (1.0, .03, .04), (0, -1.06, z + .955))
    for x, w, h, mat in ((-1.02, .22, .20, 'ochre'), (-.70, .30, .14, 'steel'), (-.32, .20, .24, 'teal'), (.10, .26, .12, 'rust'), (.46, .22, .22, 'white'), (.86, .34, .16, 'ochre')): m.box(mat, (w, .22, h), (x, -1.36, z + .505 + h / 2), bevel=.012, sym=False)
    # stacks: tyres, plates, a gear, an engine on its stand, drums
    for i, (dx, dy) in enumerate(((0, 0), (.02, -.01), (-.01, .02))): tyre(m, (-.74 + dx, 1.62 + dy, z + i * .115), .185, .115)
    tyre(m, (-.40, 1.56, z + .165), .185, .11, rot=(62, 0, 20), rim='ochre')
    for i, mat in enumerate(('steel', 'rust', 'steel', 'white')): m.box(mat, (.52, .30, .035), (.36 + .02 * (i % 2), 1.64, z + .06 + i * .042), rot=(0, 0, (i * 7) % 10 - 4), bevel=.006, sym=False)
    for q in (-.16, .16): m.box('wood', (.06, .34, .04), (.36 + q, 1.64, z + .02), sym=False)
    gear(m, 'steel', (.90, 1.60, z + .02), .22, .07, 14)
    for px, py, mat in ((1.22, 1.62, 'ochre'), (-1.22, 1.62, 'tealround'), (-1.10, 1.40, 'rust')): drum(m, mat, (px, py, z), .115, .31)
    m.mark('spark', (.0, .28, .55)); m.mark('spark', (-.55, .70, .40)); m.mark('spark', (.50, -.10, .45)); m.mark('smoke', (-.8, -1.4, 1.5)); m.mark('smoke', (.9, -1.4, 1.4)); m.mark('lamp', (0, .3, .5)); m.mark('lamp', (0, -.9, .9)); flag(m, (-1.70, -1.74, z), 2.45, (.70, .44), turn=16); return m


def bushplane(m, f):
    """A small old aeroplane with its wing on top; f = place on the ground, nose towards y."""
    ring = lambda y, w, h, z: [f.point(math.cos(math.radians(a)) * w, y, z + math.sin(math.radians(a)) * h) for a in (0, 45, 90, 135, 180, 225, 270, 315)]
    m.loft('whiteround', [ring(.56, .085, .085, .27), ring(.40, .115, .115, .27), ring(.12, .12, .15, .285), ring(-.18, .105, .13, .285), ring(-.62, .035, .055, .31)], sym=False, smooth=50); m.loft('dark', [ring(.60, .05, .05, .27), ring(.57, .092, .092, .27), ring(.44, .118, .118, .27), ring(.42, .118, .118, .27)], sym=False, smooth=40)
    m.hull('glass', [f.point(s * x, y, z) for s in (-1, 1) for x, y, z in ((.105, .24, .36), (.09, .15, .45), (.09, -.10, .45), (.10, -.18, .36))], sym=False)
    box = lambda mat, size, p, turn=(0, 0, 0), **k: m.box(mat, size, sym=False, **f(p, turn), **k)
    box('teal', (1.02, .29, .035), (0, .04, .475), bevel=.010)
    for s in (-1, 1): box('team', (.36, .29, .035), (s * .69, .04, .480), (0, -s * 1.5, 0), bevel=.010); strut(m, 'dark', f.point(s * .10, .06, .22), f.point(s * .46, .05, .462), .035, .02, sym=False); m.lathe('rubber', [(.03, 0), (.075, .005), (.075, .05), (.03, .055)], sides=10, sym=False, **f((s * .17 - .0275, .22, .075), (0, 90, 0))); strut(m, 'dark', f.point(s * .10, .20, .20), f.point(s * .17, .22, .08), .03, .02, sym=False)
    box('teal', (.56, .15, .022), (0, -.58, .335), bevel=.006); m.hull('team', [f.point(x, y, z) for x in (-.012, .012) for y, z in ((-.44, .35), (-.68, .35), (-.70, .58), (-.60, .58))], sym=False); box('dark', (.62, .012, .045), (0, .615, .27), (0, 24, 0)); m.lathe('metal', [(.04, 0), (.03, .05), (0, .07)], sides=8, sym=False, **f((0, .60, .27), (-90, 0, 0)))


def ne_airport():
    """A bush airfield: runway, half-round hangar, a tower with an old radar that turns, a wind sock in the owner's colour."""
    m = Old('ne_airport', PALETTE, 15); footing(m, 2.8, 2.6, .35); z = .15
    # runway
    x, w = 1.72, 1.62; m.box('asphalt', (w, 4.96, .025), (x, 0, z + .012), bevel=.008, sym=False); top = z + .027
    first = m.count(); m.box('white', (.05, 2.28, .006), (x - .72, 1.18, top), sym=False); m.box('white', (.05, 2.28, .006), (x + .72, 1.18, top), sym=False)
    for i in range(5): m.box('white', (.15, .50, .006), (x - .52 + i * .26, 2.06, top), sym=False)
    for y in (.36, 1.18): m.box('white', (.085, .50, .006), (x, y, top), sym=False)
    for y in (.30, 1.10, 1.90):
        for q in (-1, 1): m.box('dark', (.09, .09, .05), (x + q * .86, y, z + .03), bevel=.012, sym=False); m.box('glow', (.055, .055, .03), (x + q * .86, y, z + .062), sym=False)
    m.repeat(first, rot=(0, 0, 180), about=(x, 0, 0)); m.cyl('team', .60, .006, (x, 0, top - .002), sides=28, sym=False); band(m, 'white', (x, 0, top + .002), .60, .67, 28, .004); band(m, 'white', (x, 0, top + .003), .16, .24, 20, .004)
    # hangar: one quarter, turned about the middle
    c = (-1.56, -1.24, 0); f = frame((c[0], c[1], z)); r = 1.08; first = m.count(); m.box('concrete', (.14, 2.40, .20), f.point(r + .02, 0, .10), bevel=.02, sym=False)
    for y0, y1, mat in ((-1.14, -.78, 'teal'), (-.78, -.12, 'team'), (-.12, .12, 'teal'), (.12, .78, 'team'), (.78, 1.14, 'teal')): vault(m, mat, f, r, y0, y1, (4, 90), 8, .14, .026)
    m.repeat(first, rot=(0, 0, 180), about=c); hoop = lambda q0, q1, y0, y1, mat, steps=14: m.loft(mat, [[f.point(math.cos(a) * q, y, math.sin(a) * q) for q, y in ((q0, y0), (q1, y0), (q1, y1), (q0, y1))] for i in range(steps + 1) for a in [math.pi * i / steps]], sym=False, smooth=30)
    hoop(r - .06, r + .055, 1.10, 1.19, 'white'); hoop(r - .02, r + .04, -1.19, -1.12, 'white', 10)
    m.mesh('dark', [f.point(math.cos(a) * r * .97, 1.02, math.sin(a) * r * .97) for i in range(13) for a in [math.pi * i / 12]], [list(range(13))], sym=False); facing(m, (0, 1, 0)); m.mesh('canvasdark', [f.point(math.cos(a) * r, -1.13, math.sin(a) * r) for i in range(11) for a in [math.pi * i / 10]], [list(range(11))], sym=False); facing(m, (0, -1, 0))
    for s in (-1, 1): m.mesh('white', [f.point(s * q, y, h) for y in (1.05, 1.09) for q, h in ((.52, 0), (.52, .91), (.72, .76), (.90, .52), (.99, .24), (1.0, 0))], [list(range(6)), list(range(6, 12))] + [[i, i + 6, (i + 1) % 6 + 6, (i + 1) % 6] for i in range(6)], sym=False); m.box('ochre', (.06, .02, .74), f.point(s * .60, 1.10, .40), sym=False)
    m.box('glow', (.62, .02, .06), f.point(0, 1.045, .86), sym=False); m.box('ochre', (.96, .10, .10), f.point(0, 1.14, r + .02), sym=False, bevel=.012)
    for y in (-.38, .38): m.cyl('steel', .10, .10, f.point(0, y, r), sides=10, sym=False, bevel=.01); m.lathe('metal', [(.13, 0), (.15, .05), (.13, .10), (.05, .14), (0, .14)], f.point(0, y, r + .08), sides=10, sym=False, smooth=40)
    # tower
    x, y = .36, -1.96; t = frame((x, y, z)); m.box('concrete', (.86, .86, .34), t.point(0, 0, .17), bevel=.025, sym=False); m.box('white', (.62, .62, 1.66), t.point(0, 0, 1.17), taper=(.05, .05), bevel=.02, sym=False)
    for h in (.72, 1.42): q = .632 - .10 * (h - .34) / 1.66; m.box('ochre', (q, q, .30), t.point(0, 0, h), taper=(.009, .009), bevel=.01, sym=False)
    for h in (1.07, 1.72): m.box('glass', (.18, .02, .16), t.point(0, .315 - .03 * h, h), sym=False)
    m.box('dark', (.24, .03, .44), t.point(-.12, .43, .20), sym=False); first = m.count(); m.plate('steel', [(x + a, y + b) for a, b in octagon(.60, .42)], z + 1.96, z + 2.03, bevel=.012, sym=False)
    m.plate('dark', [(x + a, y + b) for a, b in octagon(.36, .42)], z + 2.02, z + 2.56, sym=False)
    for a in range(0, 360, 45):
        g = frame((x, y, z), (0, 0, a)); m.hull('glass', [g.point(u, o, h) for o, h, w in ((.40, 2.16, .16), (.50, 2.52, .20), (.37, 2.16, .16), (.47, 2.52, .20)) for u in (-w, w)], sym=False); m.hull('white', [g.point(u, o, h) for o, h, w in ((.415, 2.02, .172), (.425, 2.17, .176), (.36, 2.02, .172), (.36, 2.17, .176)) for u in (-w, w)], sym=False, bevel=.006)
        g = frame((x, y, z), (0, 0, a + 22.5)); m.box('white', (.045, .05, .42), sym=False, **g((0, .485, 2.34), (-15.5, 0, 0)))
    m.plate('white', [(x + a, y + b) for a, b in octagon(.60, .42)], z + 2.52, z + 2.62, .04, bevel=.018, sym=False); m.plate('team', [(x + a, y + b) for a, b in octagon(.47, .42)], z + 2.61, z + 2.64, .01, bevel=.006, sym=False); m.box('glow', (.05, .05, .05), t.point(-.30, .30, 2.68), sym=False)
    m.cyl('dark', .13, .10, t.point(0, 0, 2.63), sides=12, bevel=.012, sym=False); d = m.part('radar', 'spin', t.point(0, 0, 2.7), value=.18); m.cyl('metal', .045, .22, t.point(0, 0, 2.70), sides=8, part=d, sym=False)
    rows = [[t.point(u, .16 - .30 * (u / .56) ** 2 * .75 - .10 * ((h - 3.06) / .2) ** 2, h) for u in (-.56, -.38, -.19, 0, .19, .38, .56)] for h in (2.88, 3.0, 3.12, 3.24)]
    back = [[V(p) + V((0, .03, 0)) for p in row] for row in rows]; sheet(m, 'ochre', rows, up=(0, -1, .2), part=d, smooth=60); sheet(m, 'dark', back, up=(0, 1, -.2), part=d, smooth=60)
    for h in (2.875, 3.245): m.tube('white', [t.point(u, .175 - .30 * (u / .56) ** 2 * .75 - .085, h) for u in (-.57, -.38, -.19, 0, .19, .38, .57)], .022, sides=6, part=d, sym=False)
    strut(m, 'dark', t.point(0, 0, 2.90), t.point(0, .16, 3.04), .08, .06, part=d, sym=False); strut(m, 'dark', t.point(0, .10, 2.94), t.point(0, -.30, 3.0), .035, .035, part=d, sym=False); m.box('white', (.12, .08, .10), t.point(0, -.32, 3.02), part=d, bevel=.012, sym=False)
    m.cyl('dark', .022, 1.50, t.point(.47, -.47, 1.94), r2=.014, sides=5, sym=False); m.box('signal', (.05, .05, .06), t.point(.47, -.47, 3.46), sym=False); [m.box('dark', (.16, .06, .05), sym=False, **t((.42, -.42, h), (0, 0, -45))) for h in (2.0, 2.57)]  # beside the roof, out of the way of the radar
    # apron: aeroplane, fuel, wind sock
    A, B, C, D = V((-1.56, .24, 0)), V((-1.56, 1.60, 0)), V((-.30, 1.34, 0)), V((.90, 1.02, 0)); line = []
    for q in np.linspace(0, 1, 13): d = ((B - A) * (1 - q) ** 2 + (C - B) * 2 * q * (1 - q) + (D - C) * q * q).normalized(); p = A * (1 - q) ** 3 + B * 3 * q * (1 - q) ** 2 + C * 3 * q * q * (1 - q) + D * q ** 3 + V((0, 0, z + .003)); line.append([p + V((-d.y, d.x, 0)) * e for e in (-.026, .026)])
    sheet(m, 'strap', line); bushplane(m, frame((-1.52, 1.10, z), (0, 0, 24))); hazard(m, (-2.52, .16), (-.56, .16), .09, z + .002)
    for px, py, mat in ((-.42, .10, 'ochre'), (-.20, .22, 'ochre'), (-.26, -.02, 'rust')): drum(m, mat, (px, py, z), .115, .31)
    crate(m, (-.22, -.42, z), (.34, .30, .26), 12, rows=2, lid=3, post=.05, bevel=0); crate(m, (.02, -.70, z), (.26, .26, .22), -8, rows=2, lid=3, post=.05, bevel=0)
    m.lathe('ochre', [(0, 0), (.10, .01), (.16, .06), (.16, .62), (.10, .67), (0, .68)], (.22, 1.62, z + .28), axis='y', sides=12, sym=False, smooth=40)
    for q in (1.76, 2.14): m.box('dark', (.26, .07, .20), (.22, q, z + .10), sym=False, bevel=.01)
    stain(m, (-1.40, 1.55, z + .004), .20); stain(m, (.10, 1.40, z + .004), .16)
    x, y = .42, .66; m.cyl('dark', .08, .06, (x, y, z), sides=8, bevel=.012, sym=False); m.cyl('white', .026, 1.62, (x, y, z), r2=.02, sides=7, sym=False); k = m.part('sock', 'sway', (x, y, z + 1.56), 0, (0, 0, 1), 16.); g = frame((x, y, z + 1.56), (0, 0, 150))
    for i, mat in enumerate(('team', 'white', 'team', 'white', 'team')): u0, u1 = .04 + i * .13, .04 + (i + 1) * .13; m.loft(mat, [[g.point(u, math.cos(a) * q, -.30 * u ** 1.7 + math.sin(a) * q) for a in np.linspace(0, 2 * math.pi, 8, False)] for u in (u0, u1) for q in [.115 - .085 * u]], part=k, sym=False, smooth=60)
    m.mark('pad', (1.72, 0, z + .03)); m.mark('smoke', (-1.5, -1.2, 1.2)); m.mark('smoke', (.36, -1.96, 1.8)); m.mark('smoke', (-1.5, -.6, 1.1)); m.mark('lamp', (-1.56, .2, .5)); m.mark('lamp', (1.72, 1.9, .3)); m.mark('lamp', (1.72, -1.9, .3)); return m


# ---- things that stand about
def container(m, paint, second='oldwhite', roof=True, front=True):
    """A shipping container along y: 1.2 x 2.6, 1.24 high."""
    x, y, h = .60, 1.30, 1.24
    for sy in (-1, 1):
        m.box(paint, (.09, .09, h - .10), (x - .045, sy * (y - .045), h / 2), mirror=True, bevel=.012); m.box(paint, (2 * x - .16, .07, .08), (0, sy * (y - .04), h - .05), bevel=.010); m.box(paint, (2 * x - .16, .07, .10), (0, sy * (y - .04), .07), bevel=.010)
        for z in (.045, h - .045): m.box('dark', (.115, .13, .09), (x - .055, sy * (y - .062), z), mirror=True, bevel=.010)
    m.box(paint, (.07, 2 * y - .24, .08), (x - .035, 0, h - .05), mirror=True, bevel=.010); m.box(paint, (.07, 2 * y - .24, .11), (x - .035, 0, .07), mirror=True, bevel=.010); runs = ((-1.22, -.40, paint), (-.40, .30, second), (.30, 1.22, paint))
    for a, b, mat in runs:
        ribbed(m, mat, (x - .045, a, .11), (x - .045, b, .11), (x - .045, a, h - .08), .15, .030, up=(1, 0, 0), mirror=True)
        if roof: ribbed(m, mat, (-x + .06, a, h - .040), (-x + .06, b, h - .040), (x - .06, a, h - .040), .17, .030, sym=True)
    ribbed(m, paint, (-x + .08, -y + .05, .11), (x - .08, -y + .05, .11), (-x + .08, -y + .05, h - .08), .15, .025, up=(0, -1, 0), sym=True)
    if front:
        leaf(m, paint, frame((0, y - .035, 0)), .54, h, mirror=True)


def leaf(m, paint, f, wide, h, **k):
    """One door of a container, hinged at `wide`, with its locking bars; f stands in the middle of the sill and looks outwards."""
    if k.get('mirror'): box = lambda mat, size, p, **q: m.box(mat, size, f.point(*p), **k, **q); bar = lambda x: m.cyl('metal', .018, h - .22, f.point(x, .035, .11), sides=6, **k)
    else: box = lambda mat, size, p, **q: m.box(mat, size, sym=False, **f(p), **q); bar = lambda x: m.cyl('metal', .018, h - .22, sides=6, sym=False, **f((x, .035, .11)))
    box(paint, (wide - .03, .035, h - .22), (wide / 2, 0, h / 2), bevel=.008)
    for z in (.30, .62, .94): box(paint, (wide - .12, .02, .16), (wide / 2, .020, z), bevel=.008)
    for x in (wide * .30, wide * .72): bar(x); box('dark', (.05, .05, .06), (x, .035, .16)); box('dark', (.05, .05, .06), (x, .035, h - .16)); box('metal', (.13, .02, .03), (x + .05, .05, .52))


def ne_container():
    """A shipping container with a faded band."""
    m = Old('ne_container', PALETTE, 21); container(m, 'oldteal')
    cloth(m, 'tarpochre', [[(-.80 + .075 * i + .03 * math.sin(j * .9), -1.16 + .085 * j + .02 * math.sin(i)) for j in range(11)] for i in range(12)], 0, weight=16., folds=(8, .035)); return m


def ne_container_open():
    """A container without a roof, doors open, half unloaded; the tarpaulin is pulled back."""
    m = Old('ne_container_open', PALETTE, 22); container(m, 'oldochre', 'oldochre', roof=False, front=False); x, y, h = .60, 1.30, 1.24
    m.box('plank', (1.08, 2.46, .04), (0, 0, .10)); ribbed(m, 'rust', (x - .055, -1.22, .12), (x - .055, 1.22, .12), (x - .055, -1.22, h - .08), .15, -.026, up=(-1, 0, 0), mirror=True); ribbed(m, 'rust', (-x + .08, -y + .065, .12), (x - .08, -y + .065, .12), (-x + .08, -y + .065, h - .08), .15, .02, up=(0, 1, 0), sym=True)
    c = lambda a: (math.cos(math.radians(a)) * .54, math.sin(math.radians(a)) * .54); leaf(m, 'oldochre', frame((.60 + c(68)[0], 1.26 + c(68)[1], 0), (0, 0, 248)), .54, h); leaf(m, 'oldochre', frame((-.60, 1.26, 0), (0, 0, 130)), .54, h)
    for w in (-.95, -.45, .05): m.tube('steel', [(-x + .05, w, h - .05), (-.35, w, h + .05), (0, w, h + .08), (.35, w, h + .05), (x - .05, w, h - .05)], .02, sides=5, sym=True)
    cloth(m, 'tarp', [[(-.70 + 1.40 * i / 12, -1.38 + .105 * j + .03 * math.sin(i * 1.3)) for j in range(12)] for i in range(13)], 0, weight=2.2, folds=(9, .014))
    crate(m, (-.24, .55, .12), (.46, .50, .44), 4, rows=2, lid=4, post=.065, bevel=0); crate(m, (.30, .40, .12), (.38, .40, .36), -6, rows=2, lid=3, post=.06, bevel=0); m.box('white', (.30, .26, .20), (.29, .40, .58), rot=(0, 0, 12), bevel=.012, sym=False)
    for px, py, mat in ((.36, .92, 'tealround'), (.08, 1.02, 'rust')): drum(m, mat, (px, py, .12), .14, .40)
    crate(m, (-.18, 1.72, 0), (.42, .36, .34), 24, rows=2, lid=3, post=.055); drum(m, 'ochre', (.50, 1.98, .145), .14, .40, rot=(90, 0, 60)); bag(m, (.28, 1.56, .07), 20, (.36, .22, .14)); bag(m, (.20, 1.80, .07), -50, (.36, .22, .14)); return m


def ne_barrels():
    """Oil drums on a pallet, two that rolled off, one that leaks."""
    m = Old('ne_barrels', PALETTE, 23); r, h = .16, .45
    for x in (-.44, -.22, 0, .22, .44): m.box('wood', (.15, 1.0, .03), (x - .12, -.08, .085), sym=False, bevel=.004)
    for y in (-.54, -.08, .38): m.box('plank', (1.06, .09, .07), (-.12, y, .035), sym=False)
    for x, y, z, mat in ((-.44, -.38, .10, 'tealround'), (-.10, -.40, .10, 'ochre'), (.23, -.36, .10, 'rust'), (-.42, -.03, .10, 'rust'), (-.08, -.05, .10, 'tealround'), (-.26, .28, .10, 'whiteround'), (-.27, -.21, .55, 'ochre')): drum(m, mat, (x, y, z), r, h)
    drum(m, 'tealround', (.62, .10, r), r, h, rot=(90, 0, -28)); drum(m, 'ochre', (.18, .66, r), r, h, rot=(90, 0, 74)); stain(m, (.56, .60, .006), .26, 3); stain(m, (.72, .44, .005), .15, 5); m.cyl('metal', .028, .03, (-.02, -.12, .55), sides=6, sym=False); m.cyl('metal', .028, .03, (.29, -.30, .55), sides=6, sym=False); return m


def ne_crates():
    """Crates under a tarpaulin that is tied down."""
    m = Old('ne_crates', PALETTE, 24)
    crate(m, (-.34, -.20, 0), (.62, .62, .56), 4, rows=3, lid=4, post=.07); crate(m, (.36, -.26, 0), (.60, .54, .50), -7, rows=3, lid=4, post=.07); crate(m, (-.28, -.18, .57), (.48, .46, .38), 14, rows=2, lid=3, post=.06, mats=('wood', 'wood')); over = m.count()
    places = [[(-.92 + 1.52 * i / 18, -.80 + 1.06 * j / 13 + .03 * math.sin(i * .9)) for j in range(14)] for i in range(19)]; cloth(m, 'tarp', places, 0, weight=11., folds=(9, .022))
    look = below(m, over)
    for a, b in (((-.66, -.86), (-.50, .34)), ((-.02, -.86), (.02, .34)), ((-1.0, -.16), (.66, -.22))): path = [(a[0] + (b[0] - a[0]) * q, a[1] + (b[1] - a[1]) * q) for q in np.linspace(0, 1, 15)]; path = [(x, y, z + .012) for x, y in path for z in [look(x, y)] if z is not None]; m.tube('strap', path, .016, sides=5, sym=False)
    crate(m, (.40, .42, 0), (.44, .40, .36), 22, rows=2, lid=3, post=.055, iron=True); crate(m, (-.22, .56, 0), (.40, .34, .20), -16, rows=1, lid=0, post=.05); m.box('steel', (.30, .24, .10), (-.22, .56, .12), rot=(0, 0, -16), sym=False, bevel=.02)
    for i in range(3): m.cyl('metal', .035, .26, (-.31 + .09 * i, .44 + .0 * i, .185), rot=(-90, 0, -16), sides=7, sym=False)
    m.box('wood', (.50, .09, .025), (.70, .10, .02), rot=(0, 0, 70), sym=False); return m


def ne_truck():
    """An old lorry that stayed where it broke down: bonnet up, a wheel gone, half of the bed rotten."""
    m = Old('ne_truck', PALETTE, 25); f = frame((0, 0, -.01), (-1.6, -4.5, 0)); box = lambda mat, size, p, turn=(0, 0, 0), **k: m.box(mat, size, sym=False, **f(p, turn), **k); hull = lambda mat, pts, **k: m.hull(mat, [f.point(*p) for p in pts], sym=False, **k); both = (-1, 1)
    for s in both: box('burnt', (.08, 2.30, .10), (s * .20, -.06, .34), bevel=.008)
    for y in (.78, -.66): box('dark', (.86, .08, .08), (0, y, .24))
    for x, y in ((.44, .78), (-.44, .78), (.44, -.66)): m.lathe('rubber', [(.11, -.07), (.19, -.075), (.215, -.05), (.215, .05), (.19, .075), (.11, .07)], axis='x', sides=14, sym=False, smooth=40, at=f.point(x, y, .215)); m.lathe('oldochre', [(.12, .05), (.06, .02), (.05, .07), (0, .07)] if x > 0 else [(0, -.07), (.05, -.07), (.06, -.02), (.12, -.05)], axis='x', sides=10, sym=False, at=f.point(x, y, .215))
    m.lathe('rust', [(0, -.05), (.10, -.05), (.10, .03), (0, .03)], axis='x', sides=10, sym=False, at=f.point(-.42, -.66, .22)); tyre(m, (-.80, -.40, .0), .215, .14, rot=(0, 0, 0))
    # bonnet, engine, wings
    hull('oldteal', [(s * x, y, z) for s in both for x, y, z in ((.30, .56, .38), (.30, .56, .66), (.25, 1.16, .38), (.25, 1.16, .58))], bevel=.02); box('dark', (.40, .46, .06), (0, .84, .66), (-5, 0, 0)); box('burnt', (.20, .38, .12), (0, .84, .72), bevel=.02); box('steel', (.12, .30, .06), (.03, .84, .80), bevel=.012); m.cyl('rust', .06, .06, f.point(.0, .92, .82), sides=9, sym=False)
    m.hull('oldteal', [f.point(*p) for p in ((-.31, .56, .70), (-.31, 1.14, .62), (-.29, .56, .72), (-.29, 1.14, .64), (-.44, .57, 1.02), (-.42, 1.12, .92), (-.42, .57, 1.03), (-.40, 1.12, .93))], sym=False, bevel=.006)
    box('dark', (.40, .03, .24), (0, 1.175, .48)); [box('metal', (.025, .025, .22), (x, 1.195, .48)) for x in (-.15, -.075, 0, .075, .15)]; box('steel', (.86, .06, .09), (0, 1.25, .33), (0, 0, 2), bevel=.015)
    for s in both:
        m.loft('oldteal', [[f.point(s * x, .78 + math.cos(a) * q, .24 + math.sin(a) * q) for x, q in ((.30, .285), (.56, .285), (.56, .255), (.30, .255))] for a in [math.radians(t) for t in (-4, 30, 62, 95, 130, 165)]], sym=False, smooth=40); m.lathe('metal', [(0, 0), (.055, .02), (.075, .08), (.055, .075), (0, .05)], sides=10, sym=False, **f((s * .36, 1.02, .58), (-90, 0, 0)))
    # cab
    hull('oldteal', [(s * x, y, z) for s in both for x, y, z in ((.40, .02, .36), (.40, .56, .36), (.40, .02, .74), (.40, .56, .74))], bevel=.02); box('dark', (.70, .46, .26), (0, .28, .84)); hull('oldteal', [(s * x, y, z) for s in both for x, y, z in ((.39, .02, .98), (.39, .52, .98), (.33, .06, 1.08), (.33, .44, 1.08))], bevel=.022)
    for s in both: strut(m, 'oldteal', f.point(s * .37, .55, .72), f.point(s * .36, .49, 1.0), .05, .05, sym=False); strut(m, 'oldteal', f.point(s * .37, .04, .72), f.point(s * .36, .04, 1.0), .05, .06, sym=False)
    box('oldteal', (.03, .44, .36), (.60, .60, .56), (0, 4, -62), bevel=.008); box('dark', (.02, .30, .12), (.615, .60, .68), (0, 4, -62)); strut(m, 'oldteal', f.point(0, .555, .72), f.point(0, .50, .99), .03, .03, sym=False); box('dark', (.36, .20, .10), (.0, .16, .78), bevel=.02)
    # bed
    for i, (y0, y1) in enumerate(((-1.16, -.05), (-1.10, -.05), (-1.18, -.05), (-.70, -.05), (-1.15, -.05), (-1.16, -.42), (-1.17, -.05))): box('plank', (.115, y1 - y0, .035), (-.39 + i * .13, (y0 + y1) / 2, .455), (0, 0, (i * 5) % 3 - 1), bevel=.004)
    for y in (-.14, -.60, -1.06): box('charred', (.92, .06, .06), (0, y, .41))
    for z, y0, y1 in ((.56, -1.16, -.06), (.69, -1.12, -.06)): box('plank', (.03, y1 - y0, .10), (.46, (y0 + y1) / 2, z), bevel=.004)
    box('plank', (.03, .62, .10), (-.46, -.38, .56), bevel=.004); box('plank', (.03, .50, .10), (-.50, -.86, .50), (14, 8, 12), bevel=.004); [box('burnt', (.045, .045, .34), (s * .435, y, .60)) for s, y in ((1, -.10), (1, -.60), (1, -1.10), (-1, -.10), (-1, -.60))]; box('plank', (.92, .03, .22), (0, -1.21, .34), (12, 0, 0), bevel=.004); box('oldochre', (.94, .05, .30), (0, -.03, .62), bevel=.012)
    drum(m, 'rust', f.point(.24, -.34, .475), .14, .38); drum(m, 'tealround', f.point(-.30, -.52, .61), .135, .38, rot=(88, 0, 100)); bag(m, f.point(.22, -.80, .53), 30, (.34, .22, .13)); return m


def ne_wreck():
    """An old tank that burnt out: the turret thrown off its ring onto the engine, its gun snapped, one track shed."""
    m = Old('ne_wreck', PALETTE, 26); f = frame((-.10, 0, -.02), (1.5, 3, 0)); box = lambda mat, size, p, turn=(0, 0, 0), **k: m.box(mat, size, sym=False, **f(p, turn), **k); disc = lambda mat, x, y, z, r, w: m.lathe(mat, [(0, 0), (r, 0), (r, w * .8), (r * .8, w), (r * .5, w * .75), (r * .28, w * 1.05), (0, w * 1.05)], f.point(x, y, z), axis='x', sides=10, sym=False, smooth=40)
    m.prism('dark', [(-1.04, .28), (-.92, .16), (.88, .16), (1.10, .34), (1.10, .50), (-1.08, .50)], .40, **f()); m.prism('burnt', [(-1.16, .48), (-1.16, .66), (-1.08, .72), (.40, .73), (1.18, .52), (1.20, .42), (1.10, .40)], .44, sym=False, bevel=.016, **f())
    # left: the track still on
    m.prism('burnt', [(-1.12, .18), (-.96, .02), (.92, .02), (1.14, .22), (1.18, .36), (1.06, .47), (-1.02, .47), (-1.16, .34)], .15, x=-.60, sym=False, bevel=.02, **f()); first = m.count(); box('rust', (.31, .055, .02), (-.60, -1.0, .475)); [m.repeat(first, at=V(f.point(0, .125 * i, 0)) - V(f.point(0, 0, 0)), last=first + 1) for i in range(1, 17)]
    for y in (-.66, -.33, 0, .33, .66): disc('rust', -.80, y, .19, .155, .07)
    box('burnt', (.36, 1.50, .03), (-.62, -.38, .56), (0, 2, 0), bevel=.006); box('burnt', (.36, .60, .03), (-.62, .74, .53), (-9, 8, 3), bevel=.006)
    # right: bare wheels, the track lies beside them
    for y, r in ((-.99, .15), (-.66, .165), (-.33, .165), (.33, .165), (.66, .165), (1.02, .16)): disc('rust', .50, y, .19 if abs(y) < .9 else .26, r, .16)
    path = [V((.74, 1.12, .03)), V((.84, .80, .02)), V((.90, .4, .02)), V((.90, -.1, .02)), V((.84, -.55, .02)), V((.74, -.98, .02)), V((.70, -1.20, .05))]; runs = [(p.lerp(q, k), q - p) for p, q in zip(path, path[1:]) for k in (0, .33, .66)]; p0, d0 = runs[0]; t0 = math.degrees(math.atan2(d0.y, d0.x)); first = m.count(); m.box('burnt', (.125, .30, .035), p0, rot=(0, 0, t0), sym=False, bevel=.006); m.box('rust', (.035, .26, .025), p0 + V((0, 0, .028)), rot=(0, 0, t0), sym=False)
    for q, d in runs[1:]: m.repeat(first, at=q - p0, rot=(0, 0, math.degrees(math.atan2(d.y, d.x)) - t0), about=p0, last=first + 2)
    box('burnt', (.30, .52, .028), (.62, -.86, .55), (4, -14, -6), bevel=.006); m.hull('burnt', [f.point(*p) for p in ((.44, .30, .56), (.44, .95, .52), (.80, .42, .60), (.66, .90, .66), (.44, .30, .585), (.44, .95, .545), (.80, .42, .625), (.66, .90, .685))], sym=False)
    # deck: the open ring where the turret sat, hatches
    m.lathe('rust', [(.36, 0), (.36, .035), (.45, .035), (.47, -.07)], f.point(0, .16, .722), sides=20, sym=False, smooth=20); m.cyl('rubber', .37, .012, f.point(0, .16, .729), sides=20, sym=False); box('rust', (.10, .50, .03), (.08, .16, .742), (0, 0, 28)); box('burnt', (.16, .20, .05), (-.12, .10, .745), (6, 8, 50))
    box('burnt', (.30, .22, .05), (-.20, .80, .640), (-14, 0, 0), bevel=.012); box('dark', (.20, .03, .07), (-.20, .90, .625), (-14, 0, 0)); box('rust', (.20, .22, .03), (.24, .76, .665), (-14, 0, 24), bevel=.008)
    # turret, thrown onto the engine deck, its gun snapped
    t = frame(f.point(.06, -.70, .865), (-12, -11, 112)); m.lathe('burnt', [(.40, -.05), (.50, .0), (.53, .09), (.48, .20), (.37, .29), (.21, .335), (0, .34)], sides=18, sym=False, smooth=42, scale=(1, 1.14, 1), **t((0, 0, 0))); m.hull('burnt', [t.point(s * x, y, z) for s in (-1, 1) for x, y, z in ((.20, .42, .05), (.20, .42, .25), (.15, .68, .08), (.15, .68, .22))], sym=False, bevel=.02)
    m.tube('burnt', [t.point(0, .62, .15), t.point(0, .92, .12), t.point(.02, 1.20, .04), t.point(.05, 1.40, -.06)], [.075, .062, .056, .060], sides=10, sym=False, smooth=40); m.tube('rubber', [t.point(.05, 1.395, -.057), t.point(.0515, 1.41, -.065)], .042, sides=8, sym=False)
    m.cyl('rubber', .15, .03, sides=12, sym=False, **t((-.16, -.12, .315))); m.cyl('burnt', .155, .035, sides=12, sym=False, bevel=.008, **t((-.16, -.29, .36), (76, 0, 0))); m.cyl('burnt', .11, .05, sides=10, sym=False, bevel=.010, **t((.18, -.10, .31)))
    m.hull('rubber', [t.point(.505 + d, y, z) for d in (0, .02) for y, z in ((-.12, .10), (-.02, .04), (.08, .08), (.06, .18), (-.05, .20))], sym=False)
    r = random.Random(5)
    for i in range(9): a = r.uniform(0, 6.28); d = r.uniform(.95, 1.30); m.box('burnt' if i % 2 else 'rust', (r.uniform(.06, .16), r.uniform(.05, .12), .025), (math.cos(a) * d * .8, math.sin(a) * d, .015), rot=(r.uniform(-15, 15), r.uniform(-15, 15), r.uniform(0, 180)), sym=False)
    return m


# ---- walls of a house
def cut(m, material, f, outline, y0, y1, **k):
    """A flat piece with the outline (along, up) in the frame f, from y0 to y1."""
    n = len(outline); m.mesh(material, [f.point(p[0], y, p[1]) for y in (y0, y1) for p in outline], [list(range(n)), list(range(2 * n - 1, n - 1, -1))] + [[i, i + n, (i + 1) % n + n, (i + 1) % n] for i in range(n)], sym=False, **{'smooth': 20, **k})


def toothed(r, a, b, step=.17):
    """The upper edge of a broken wall from a to b, in steps like bricks."""
    n = max(1, round(abs(b[0] - a[0]) / step)); out = []
    for i in range(n): z = a[1] + (b[1] - a[1]) * (i + .5) / n + r.uniform(-.07, .07); out += [(a[0] + (b[0] - a[0]) * i / n, z), (a[0] + (b[0] - a[0]) * (i + 1) / n, z)]
    return out


def wall(m, f, outline, front='plaster', back='plasterteal', thick=.15, seed=0):
    """Bricks with plaster on both sides that has come off along the broken edges. outline: (along, up), a third value fixes how far the plaster stays back there.
    The bricks exist only along the edges, where they show, in short pieces that fill the picture better."""
    r = random.Random(seed); n = len(outline); P = [V(p[:2]) for p in outline]; inside = []; h = thick / 2
    for i, q in enumerate(P): e, g = q - P[i - 1], P[(i + 1) % n] - q; e, g = (e if e.length > 1e-6 else g).normalized(), (g if g.length > 1e-6 else e).normalized(); d = V((-e.y - g.y, e.x + g.x)); inside.append(d / max(d.length, .3))
    depth = [[p[2] if len(p) > 2 else r.uniform(.03, .13) for p in outline] for _ in (1, -1)]
    for a in range(0, n, 3):
        row = [i % n for i in range(a, min(a + 3, n) + 1)]; k = len(row); points = [f.point(q.x, y, q.y) for i in row for y, q in ((h, P[i]), (-h, P[i]), (-h, P[i] + inside[i] * (depth[1][i] + .04)), (h, P[i] + inside[i] * (depth[0][i] + .04)))]
        m.mesh('brick', points, [[0, 1, 2, 3], [4 * k - 1, 4 * k - 2, 4 * k - 3, 4 * k - 4]] + [[4 * i + j, 4 * i + 4 + j, 4 * i + 4 + (j + 1) % 4, 4 * i + (j + 1) % 4] for i in range(k - 1) for j in range(4)], sym=False, smooth=20)
    for mat, s, off in ((front, 1, depth[0]), (back, -1, depth[1])): cut(m, mat, f, [tuple(q + d * w) for q, d, w in zip(P, inside, off)], s * h, s * (h + .018))


def heap(m, at, r, h, count, seed, mats=('bricks', 'plaster', 'bricks', 'concrete'), mound='plaster'):
    """What fell down: a mound of dust with bricks and lumps on it."""
    q = random.Random(seed); x, y = at; rock(m, mound, (x, y, 0), (2 * r * .86, 2 * r * .80, 1.5 * h), corners=10, bevel=0, seed=seed); first = m.count(); p0 = V((x, y, h * .8)); m.box('bricks', (.155, .078, .062), p0, rot=(8, 0, 20), sym=False)
    for i in range(count):
        a = q.uniform(0, 6.28); d = r * math.sqrt(q.uniform(.02, 1.25)); p = V((x + math.cos(a) * d, y + math.sin(a) * d, max(.03, h * .82 * (1 - (d / r) ** 1.6))))
        if i % 3: m.repeat(first, at=p - p0, rot=(q.uniform(-30, 30), q.uniform(-30, 30), q.uniform(0, 180)), about=p0, last=first + 1)
        else: size = q.uniform(.10, .24); rock(m, mats[i // 3 % len(mats)], tuple(p), (size * 1.3, size, size * .7), (q.uniform(-20, 20), q.uniform(-20, 20), q.uniform(0, 180)), corners=5, bevel=0)


def ne_ruin_1():
    """The corner of a house: two walls, a window, the floor, beams of the roof."""
    m = Old('ne_ruin_1', PALETTE, 27); r = random.Random(27); f = frame((0, -1.32, 0)); g = frame((-1.34, -1.32, 0), (0, 0, 90))
    top = toothed(r, (-.34, 1.62), (-1.41, 1.92)); wall(m, f, [(-1.41, 0, .0), (-.34, 0, .0), (-.34, .62, .0), (-.68, .62, .012), (-.68, 1.30, .012), (-.34, 1.30, .0), (-.34, top[0][1], .0)] + top[1:], 'plasterteal', 'plaster', seed=1)
    top2 = toothed(r, (1.38, .34), (-.34, 1.62)); wall(m, f, [(-.34, 0, .0), (1.38, 0, .0)] + top2[:-1] + [(-.34, top[0][1], .0), (-.34, 1.30, .0), (.0, 1.30, .012), (.0, .62, .012), (-.34, .62, .0)], 'plasterteal', 'plaster', seed=2)
    top3 = toothed(r, (1.02, 1.36), (.075, 1.80)); wall(m, g, [(.075, 0, .0), (1.02, 0, .0), (1.02, .60, .0), (.70, .60, .012), (.70, 1.18, .012), (1.02, 1.18, .0), (1.02, top3[0][1], .0)] + top3[1:], 'plaster', 'plasterteal', seed=3)
    top4 = toothed(r, (2.45, .22), (1.02, 1.36)); wall(m, g, [(1.02, 0, .0), (2.45, 0, .0)] + top4[:-1] + [(1.02, top3[0][1], .0), (1.02, 1.18, .0), (1.34, 1.18, .012), (1.34, .60, .012), (1.02, .60, .0)], 'plaster', 'plasterteal', seed=4)
    for w, a, b in ((f, -.68, .0), (g, .70, 1.34)):
        z0, z1 = (.62, 1.30) if w is f else (.60, 1.18)
        for p, q in (((a + .03, z0), (a + .03, z1)), ((b - .03, z0), (b - .03, z1)), ((a, z0 + .025), (b, z0 + .025)), ((a, z1 - .025), (b, z1 - .025)), (((a + b) / 2, z0), ((a + b) / 2 + .04, z0 + .40))): strut(m, 'wood', w.point(p[0], 0, p[1]), w.point(q[0], 0, q[1]), .06, .06, sym=False)
        m.box('concrete', (b - a + .16, .24, .05), sym=False, bevel=.01, **w(((a + b) / 2, 0, z0 - .02)))
    # floor in broken plates, boards on it, beams
    for pts, tilt in ((((-1.26, -1.24), (.10, -1.24), (.16, -.12), (-.42, .10), (-1.26, .02)), (0, 0, 0)), (((.14, -1.24), (1.22, -1.24), (1.30, -.52), (.98, -.10), (.20, -.14)), (1.5, 1, 0)), (((-1.26, .06), (-.40, .14), (-.20, .72), (-.62, 1.16), (-1.26, 1.06)), (-1.5, 0, 0))): w = frame((0, 0, -.02), tilt); m.mesh('concrete', [w.point(x, y, z) for z in (0, .075) for x, y in pts], [list(range(5))[::-1], list(range(5, 10))] + [[i, (i + 1) % 5, (i + 1) % 5 + 5, i + 5] for i in range(5)], sym=False, bevel=.012)
    for i, (y0, y1) in enumerate(((-1.20, -.32), (-1.20, -.10), (-1.20, -.45), (-1.20, .0), (-1.20, -.62))): m.box('plank', (.145, y1 - y0, .025), (-1.14 + i * .155, (y0 + y1) / 2, .072), rot=(0, 0, (i * 3) % 4 - 1.5), sym=False)
    for a, b, w in (((-.90, -1.26, 1.70), (.30, .50, .05), .10), ((-1.28, -.20, 1.50), (-.10, .84, .05), .10), ((.30, -1.24, 1.20), (.92, .10, .06), .09)): strut(m, 'charred', a, b, w, w * 1.1, sym=False, bevel=.008)
    m.box('steel', (.34, .30, .40), (-1.08, -.98, .28), sym=False, bevel=.02); m.box('dark', (.20, .02, .16), (-1.08, -.825, .30), sym=False); m.cyl('rust', .05, .70, (-1.08, -1.04, .48), sides=8, sym=False)
    heap(m, (.78, -.86), .52, .34, 20, 3); heap(m, (-1.02, .98), .40, .24, 13, 4); heap(m, (.20, .50), .24, .08, 7, 6); return m


def ne_ruin_2():
    """The chimney is what is left of a house, with a piece of the gable and the tin roof that slid off."""
    m = Old('ne_ruin_2', PALETTE, 28); r = random.Random(14); f = frame((0, -1.02, 0)); x, y = .52, -1.0
    # chimney with its fireplace
    m.box('brick', (.84, .56, 1.0), (x, y, .50), taper=(.02, .02), sym=False, bevel=.012); m.hull('brick', [(x + sx * a, y + sy * b, z) for sx in (-1, 1) for sy in (-1, 1) for a, b, z in ((.40, .26, 1.0), (.24, .20, 1.30))], sym=False, bevel=.012); m.box('brick', (.46, .38, .86), (x, y, 1.72), taper=(.012, .012), sym=False, bevel=.012); m.box('concrete', (.58, .50, .07), (x, y, 2.10), sym=False, bevel=.014)
    m.box('brick', (.20, .38, .16), (x - .13, y, 2.20), sym=False); m.box('brick', (.24, .17, .24), (x + .10, y - .10, 2.24), sym=False); m.box('dark', (.20, .16, .02), (x + .02, y + .03, 2.14), sym=False)
    m.box('dark', (.40, .06, .42), (x, y + .27, .27), sym=False); m.box('concrete', (.62, .10, .09), (x, y + .30, .52), sym=False, bevel=.012); m.box('concrete', (.70, .40, .07), (x, y + .44, .03), sym=False, bevel=.012); m.box('charred', (.26, .06, .06), (x, y + .34, .10), rot=(0, 0, 18), sym=False)
    # gable to the left of it, low wall to the right and in front
    top = toothed(r, (.12, 1.84), (-1.40, .86)); wall(m, f, [(-1.40, 0, .0), (.12, 0, .0)] + top, 'plaster', 'plasterteal', seed=5); top = toothed(r, (1.42, .30), (.92, .92)); wall(m, f, [(.92, 0, .0), (1.42, 0, .0)] + top, 'plaster', 'plasterteal', seed=6)
    m.box('dark', (.34, .19, .40), (-.62, -1.02, .78), sym=False); [strut(m, 'wood', (-.62 + a, -1.02, .78 + b), (-.62 + c, -1.02, .78 + d), .20, .045, sym=False) for a, b, c, d in ((-.19, -.22, -.19, .22), (.19, -.22, .19, .22), (-.21, .22, .21, .22), (-.23, -.22, .23, -.22), (0, -.2, 0, .2))]
    g = frame((-1.33, -1.02, 0), (0, 0, 90)); top = toothed(r, (1.96, .20), (.075, .84)); wall(m, g, [(.075, 0, .0), (1.96, 0, .0)] + top, 'plaster', 'plasterteal', seed=7); g = frame((1.35, -.40, 0), (0, 0, 90)); top = toothed(r, (1.30, .16), (.0, .46)); wall(m, g, [(.0, 0, .0), (1.30, 0, .0)] + top, 'plasterteal', 'plaster', seed=8)
    # floor, the roof on it: rafters and sheets of tin
    m.mesh('concrete', [(a, b, z) for z in (-.02, .05) for a, b in ((-1.26, -.95), (1.28, -.95), (1.28, .30), (.86, .92), (.10, .72), (-.40, 1.10), (-1.26, .86))], [list(range(7))[::-1], list(range(7, 14))] + [[i, (i + 1) % 7, (i + 1) % 7 + 7, i + 7] for i in range(7)], sym=False, bevel=.012)
    for a in (-1.12, -.62, -.14): strut(m, 'charred', (a, -.92, 1.16 + (a + 1.1) * .45), (a + .10, .62, .10), .09, .10, sym=False, bevel=.008)
    strut(m, 'charred', (-1.24, -.34, .80), (.18, -.30, 1.02), .07, .07, sym=False); strut(m, 'charred', (.30, .20, .08), (1.14, -.44, .52), .09, .09, sym=False, bevel=.008)
    slope = lambda a, b: (a, -.98 + b, 1.34 + (a + 1.1) * .43 - b * .80); ribbed(m, 'rust', slope(-1.26, .06), slope(-.66, .06), slope(-1.18, 1.20), .12, .024); ribbed(m, 'oldteal', V(slope(-.70, .10)) + V((0, 0, .02)), V(slope(-.12, .10)) + V((0, 0, .02)), V(slope(-.60, 1.46)) + V((0, 0, .02)), .12, .024); ribbed(m, 'rust', (.26, .30, .30), (.82, .52, .24), (.02, .86, .07), .12, .024)
    heap(m, (.98, .02), .40, .22, 12, 9); heap(m, (-.96, 1.02), .34, .16, 9, 10); heap(m, (.36, -.30), .30, .14, 8, 11); m.tube('rust', [(.98, -.70, .05), (.98, -.70, .62), (1.10, -.62, .78), (1.22, -.56, .74)], .03, sides=6, sym=False); return m


def ne_pylon():
    """A power pole that leans a little, with a transformer and torn cables."""
    m = Old('ne_pylon', PALETTE, 29); f = frame((0, 0, -.06), (1.5, 1.2, 0)); m.tube('plank', [f.point(0, 0, z) for z in (0, 1.4, 2.8, 4.02)], [.105, .092, .078, .066], sides=9, sym=False, smooth=50); m.lathe('steel', [(.074, 0), (.080, .02), (.03, .07), (0, .075)], sides=9, sym=False, **f((0, 0, 4.0)))
    m.lathe('concrete', [(.21, 0), (.21, .12), (.16, .20), (.11, .22)], (0, 0, -.02), sides=9, sym=False); rubble(m, 'rock', 7, .20, .34, (.08, .15), 3)
    for z, w, n in ((3.62, 1.62, 4), (3.16, 1.26, 4)):
        m.box('wood', (w, .10, .12), sym=False, bevel=.010, **f((0, .10, z))); m.box('steel', (.16, .05, .16), sym=False, bevel=.01, **f((0, .16, z)))
        for s in (-1, 1): strut(m, 'steel', f.point(s * w * .32, .12, z - .04), f.point(s * .06, .10, z - .34), .035, .025, sym=False)
        for i in range(n): u = (i / (n - 1) - .5) * (w - .14); m.lathe('tealround' if z > 3.4 else 'whiteround', [(.030, 0), (.050, .015), (.050, .05), (.032, .06), (.046, .075), (.046, .11), (.018, .14), (0, .145)], sides=8, sym=False, smooth=40, **f((u, .10, z + .06)))
    m.lathe('whiteround', [(.12, 0), (.17, .02), (.17, .40), (.185, .41), (.185, .44), (.12, .47), (0, .48)], sides=14, sym=False, smooth=40, **f((.0, .30, 2.40))); m.box('steel', (.10, .20, .06), sym=False, **f((0, .16, 2.52))); m.box('steel', (.10, .20, .06), sym=False, **f((0, .16, 2.78)))
    for i in range(5): m.box('dark', (.02, .05, .30), sym=False, **frame(f.point(0, .30, 2.63), (0, 0, 30 + i * 60))((.182, 0, 0)))
    for s in (-1, 1): m.lathe('tealround', [(.028, 0), (.040, .02), (.024, .05), (.036, .07), (.016, .12)], sides=7, sym=False, **f((s * .08, .30, 2.87))); m.tube('dark', [f.point(s * .08, .30, 2.98), f.point(s * .16, .26, 3.10), f.point(s * .20, .12, 3.24)], .017, sides=5, sym=False)
    m.tube('dark', [f.point(.74, .10, 3.80), f.point(.80, .30, 3.66), f.point(.84, .52, 3.05), f.point(.80, .60, 2.30), f.point(.86, .66, 1.75)], .019, sides=5, sym=False); m.tube('dark', [f.point(-.56, .10, 3.34), f.point(-.62, -.14, 3.20), f.point(-.64, -.34, 2.70), f.point(-.58, -.42, 2.25)], .019, sides=5, sym=False)
    m.box('ochre', (.16, .03, .22), sym=False, bevel=.006, **f((0, .11, 1.40))); m.box('steel', (.20, .13, .30), sym=False, bevel=.014, **f((0, -.15, 1.05))); m.tube('steel', [f.point(0, -.12, 1.2), f.point(0, -.10, 2.45)], .02, sides=5, sym=False); return m


def ne_tower():
    """A watchtower of timber: an open platform with a lamp and sandbags, a tin roof over its back half, a ladder on the side."""
    m = Old('ne_tower', PALETTE, 30); z = 1.86; at = lambda q: .74 - .26 * q / z
    for y in (-1, 1):
        strut(m, 'plank', (.74, y * .74, -.05), (.48, y * .48, z), .12, .12, mirror=True, bevel=.012); m.box('concrete', (.25, .25, .16), (.74, y * .74, .05), mirror=True, bevel=.02); m.box('plank', (2 * at(1.0) + .20, .06, .11), (0, y * (at(1.0) + .05), 1.0), bevel=.008)
        for a, b in ((.20, .93), (1.09, 1.77)): strut(m, 'wood', (-at(a), y * (at(a) + .06), a), (at(b), y * (at(b) + .06), b), .03, .09, mirror=True); strut(m, 'wood', (at(a) + .06, -y * at(a), a), (at(b) + .06, y * at(b), b), .03, .09, mirror=True)
    m.box('plank', (.06, 2 * at(1.0) + .20, .11), (at(1.0) + .05, 0, 1.0), mirror=True, bevel=.008)
    # platform, wider than the legs towards the front
    m.box('plank', (.11, 1.66, .13), (.48, .12, z + .03), mirror=True, bevel=.010); strut(m, 'plank', (.52, .50, z - .52), (.48, .86, z - .02), .07, .08, mirror=True); top = z + .135
    for i in range(9): m.box('wood' if i % 4 else 'plank', (1.40 - .05 * (i % 3 == 1), .168, .04), (.012 * (i % 3 - 1), -.60 + i * .18, z + .115), sym=False)
    for i, h in enumerate((.12, .28, .44)):
        m.box(('plank', 'wood', 'oldteal')[i], (1.44, .035, .135), (.012 * (i - 1), .905, top + h), sym=False, bevel=.006); m.box(('wood', 'plank', 'wood')[i], (1.44, .035, .135), (0, -.665, top + h), bevel=.006); m.box(('wood', 'oldochre', 'plank')[i], (.035, 1.56, .135), (.70, .12, top + h), mirror=True, bevel=.006)
    for y, h in ((.86, .60), (-.62, 1.00), (.16, 1.30)): m.box('plank', (.08, .08, h), (.655, y, top + h / 2), mirror=True, bevel=.010)
    # roof: three sheets of tin on two beams, held down by a tyre and stones; the one on the right is too short
    roof = lambda x, y, lift=0.: (x, y, top + 1.385 + (y - .16) * .385 + lift)
    for y in (-.62, .16): m.box('plank', (1.56, .07, .08), roof(0, y, -.05), bevel=.008)
    strut(m, 'plank', roof(.80, -.90, -.035), roof(.80, .32, -.035), .05, .06, mirror=True); strut(m, 'plank', roof(.50, -.90, -.035), roof(.50, .32, -.035), .05, .06, sym=False)
    for x0, x1, y1, y0, mat, lift in ((-.86, -.28, .36, -.92, 'rust', 0), (-.30, .30, .44, -.88, 'oldteal', .014), (.28, .86, .34, -.50, 'rust', .002)): ribbed(m, mat, roof(x0, y1, lift), roof(x1, y1, lift), roof(x0, y0, lift), .115, .024)
    tyre(m, roof(-.04, -.32, .03), .19, .10, rot=(21, 0, 0), sides=12); rock(m, 'rock', roof(-.62, -.60, .06), (.20, .15, .12), corners=5, bevel=0); rock(m, 'rock', roof(.60, .08, .06), (.17, .14, .11), corners=5, bevel=0)
    # lamp on the front corner, a lantern under the roof, sandbags on the rail
    f = frame((.38, .82, top + .78), (12, 0, -16)); m.cyl('dark', .035, .24, (.38, .82, top + .44), sides=6, sym=False); m.lathe('steel', [(0, -.17), (.09, -.155), (.145, -.05), (.16, .09), (.16, .115), (.138, .115)], sides=14, sym=False, smooth=40, **f((0, 0, 0), (-90, 0, 0))); m.cyl('glow', .134, .012, sides=14, sym=False, **f((0, .110, 0), (-90, 0, 0)))
    for s in (-1, 1): m.box('dark', (.022, .05, .24), sym=False, **f((s * .172, 0, -.09)))
    m.box('glow', (.075, .075, .09), (-.40, .22, top + 1.13), sym=False); m.box('dark', (.10, .10, .03), (-.40, .22, top + 1.19), sym=False)
    for x, t in ((-.52, 4), (-.22, -5), (.07, 3)): bag(m, (x, .90, top + .565), t, (.31, .20, .125))
    crate(m, (-.38, .34, top), (.36, .30, .26), 10, rows=2, lid=3, post=.05, bevel=0)
    # ladder, things at the foot
    for y in (-.02, .30): strut(m, 'wood', (-1.22, y, 0), (-.75, y, top + .34), .045, .05, sym=False)
    step = lambda i: V((-1.22, .14, 0)).lerp(V((-.75, .14, top + .34)), (i + .7) / 10); first = m.count(); m.box('plank', (.035, .32, .045), step(0), sym=False)
    for i in range(1, 9): m.repeat(first, at=step(i) - step(0), last=first + 1)
    bags(m, [(.52, 1.12, 0), (.98, .98, 0), (1.12, .52, 0)], 1, (.31, .19, .125), 2, 9); bag(m, (.94, .98, .165), -28, (.31, .19, .125)); drum(m, 'oldteal', (.26, -.22, 0), .15, .42); m.mark('lamp', (.6, 1.8, .3)); return m


def ne_barrier():
    """Three concrete barriers in a row along y: one stands, one was pushed aside, one was knocked over and broke; a cross of steel beams closes the gap."""
    m = Old('ne_barrier', PALETTE, 31); side = ((.30, 0), (.30, .11), (.185, .34), (.14, .78)); shape = list(side) + [(-x, z) for x, z in side[::-1]]; L = .475; skin = ((.194, .335, 0), (.1485, .785, .45), (-.1485, .785, .75), (-.194, .335, 1.20))
    for f, hit in ((frame((.02, -1.09, 0), (0, 0, 3)), False), (frame((-.05, -.07, 0), (0, 0, -9)), False), (frame((-.24, .97, .30), (0, 103.4, 13)), True)):
        rings = [[f.point(x, q, z) for x, z in shape] for q in (-L, L if not hit else .14)]; up = V(f.point(0, 0, 1)) - V(f.point(0, 0, 0))
        if hit: rings += [[f.point(x * .92 - .02, .30 + .10 * (z - .3), .05 + z * .84) for x, z in shape], [f.point(x * .52 - .05, .43, .18 + z * .46) for x, z in shape]]
        m.loft('cast', rings, sym=False, bevel=.02, smooth=32)
        for k in range(3 if hit else 5): sheet(m, 'dark' if k % 2 else 'oldochre', [[f.point(x, -.455 + k * .11 + .31 * w + d, z) for d in (0, .11)] for x, z, w in skin], up=up)  # slanting bands that run over the top
        for q in (-.30, .30) if not hit else (): m.tube('rust', [f.point(0, q - .07, .76), f.point(0, q - .055, .85), f.point(0, q + .055, .85), f.point(0, q + .07, .76)], .02, sides=5, sym=False)
        if hit:
            for x, z, d, e in ((-.12, .22, .11, -.03), (.02, .38, .14, .06), (-.09, .52, .08, .10), (.05, .16, .12, -.02)): m.tube('rust', [f.point(x, .36, z), f.point(x, .36 + d, z + e * .3), f.point(x - .02, .40 + d * 1.6, z + e * 1.6)], .017, sides=5, sym=False)
    c = V((-.66, .39, .27))
    for i in range(3):
        a = math.radians(i * 120 + 20); d = V((math.cos(a) * .816, math.sin(a) * .816, .577)) * .47; off = V((math.cos(a + 1.57), math.sin(a + 1.57), 0)) * .045
        strut(m, 'rust', c - d + off, c + d + off, .11, .026, sym=False); strut(m, 'rust', c - d + off - V((0, 0, .05)), c + d + off - V((0, 0, .05)), .026, .10, sym=False)
    r = random.Random(8)
    for i in range(10): s = r.uniform(.07, .18); rock(m, 'cast', (.10 + r.uniform(-.34, .40), 1.35 + r.uniform(-.12, .10), s * .25), (s * 1.3, s, s * .8), (r.uniform(-20, 20), r.uniform(-20, 20), r.uniform(0, 180)), corners=5, bevel=0)
    m.box('dark', (.15, .13, .06), (-.06, -.05, .80), sym=False, bevel=.012); m.lathe('flame', [(.052, 0), (.057, .05), (.038, .10), (0, .115)], (-.06, -.05, .83), sides=8, sym=False, smooth=50); tyre(m, (.47, -1.17, .13), .24, .15, rot=(0, -64, 0), sides=14); return resize(m, .95)


def ne_pipes():
    """Four metres of pipeline along y; the ends fit the next piece."""
    m = Old('ne_pipes', PALETTE, 32); tubes = ((-.24, .66, .20, 'tealround', 12), (.20, .60, .135, 'whiteround', 10), (.44, .54, .065, 'oldochre', 8))
    for x, z, r, mat, n in tubes:
        m.tube(mat, [(x, -2, z), (x, -.67, z), (x, .67, z), (x, 2, z)], r, sides=n, sym=False, smooth=50)
        for y0, y1 in ((-2, -1.955), (-.045, .045), (1.955, 2)): m.tube('steel', [(x, y0, z), (x, y1, z)], r * 1.28, sides=n, sym=False, bevel=0)
        for y in (-1.45, -.55, .72, 1.42): m.tube('dark', [(x, y - .025, z), (x, y + .025, z)], r * 1.07, sides=n, sym=False)
    for y in (-1.0, 1.0):
        m.box('concrete', (.98, .30, .20), (.07, y, .09), sym=False, bevel=.022); m.box('steel', (.94, .12, .09), (.07, y, .41), sym=False, bevel=.010)
        for x in (-.30, .44): m.box('steel', (.09, .10, .22), (x, y, .29), sym=False, bevel=.008)
        for x, z, r, _, _ in tubes: m.box('dark', (r * 1.5, .14, z - r - .44 + .05), (x, y, (z - r + .47) / 2), sym=False)
    # valve on the thick pipe, gauge on the middle one, a clamp over a leak
    m.box('steel', (.36, .22, .36), (-.24, .36, .68), sym=False, bevel=.03); m.cyl('metal', .035, .16, (-.24, .36, .86), sides=7, sym=False); m.tube('clothred', [(-.24 + math.cos(a) * .17, .36 + math.sin(a) * .17, 1.0) for a in np.linspace(0, 2 * math.pi, 15)], .026, sides=6, sym=False); [m.box('clothred', (.32, .035, .02), (-.24, .36, 1.0), rot=(0, 0, a), sym=False) for a in (20, 80, 140)]
    m.tube('steel', [(.20, -.40, .72), (.20, -.40, .84)], .025, sides=6, sym=False); m.cyl('whiteround', .06, .04, (.20, -.42, .88), rot=(-60, 0, 0), sides=10, sym=False); m.tube('rust', [(-.24, -1.22, .66), (-.24, -1.10 + .24, .66)], .222, sides=12, sym=False, bevel=.008)
    stain(m, (-.30, -.62, .006), .24, 2); drum(m, 'ochre', (.62, -.30, 0), .13, .36); m.box('wood', (.60, .12, .03), (.66, .40, .015), rot=(0, 0, 70), sym=False); rubble(m, 'rock', 6, .50, .74, (.07, .14), 5); return m


def ne_windmill():
    """An old wind pump: wheel, vane, steel tower, a trough of water."""
    m = Old('ne_windmill', PALETTE, 33); z = 2.88; at = lambda q: .60 - .49 * q / 2.7
    for y in (-1, 1): strut(m, 'rust', (.60, y * .60, -.04), (.11, y * .11, 2.72), .065, .065, mirror=True, bevel=.006); m.box('concrete', (.22, .22, .12), (.60, y * .60, .05), mirror=True, bevel=.02)
    for q in (.75, 1.45, 2.05):
        for y in (-1, 1): m.box('steel', (2 * at(q), .045, .055), (0, y * at(q), q))
        m.box('steel', (.045, 2 * at(q), .055), (at(q), 0, q), mirror=True)
    for a, b in ((.10, .75), (.75, 1.45)):
        for y in (-1, 1): strut(m, 'steel', (-at(a), y * at(a), a), (at(b), y * at(b), b), .032, .032, mirror=True); strut(m, 'steel', (at(a), -y * at(a), a), (at(b), y * at(b), b), .032, .032, mirror=True)
    m.box('wood', (.62, .62, .045), (0, 0, 2.26), bevel=.008); m.cyl('metal', .028, 2.6, (0, 0, .1), sides=7); m.lathe('tealround', [(.12, 0), (.12, .06), (.07, .08), (.07, .42), (.10, .44), (.10, .50), (.05, .54)], (0, 0, 0), sides=10)
    # head and vane
    m.box('dark', (.20, .46, .20), (0, 0, z), bevel=.025); m.cyl('dark', .08, .22, (0, 0, 2.69), sides=10); m.cyl('metal', .045, .22, (0, .20, z), axis='y', sides=8); strut(m, 'steel', (0, -.20, z), (0, -.98, z + .06), .045, .06)
    m.hull('oldochre', [(x, y, q) for x in (-.012, .012) for y, q in ((-.66, z - .10), (-.66, z + .22), (-1.22, z - .24), (-1.30, z + .06), (-1.22, z + .36))], bevel=.004); m.box('clothred', (.030, .10, .34), (0, -.80, z + .06))
    # wheel: it leans back a little and its twelve blades stand flat, so that all of them show
    c = V((0, .44, z + .02)); tilt = Euler((math.radians(10), 0, 0)).to_matrix(); axis = tilt @ V((0, 1, 0)); w = m.part('wheel', 'spin', c, 0, tuple(axis), .14); about = lambda a: tuple(math.degrees(q) for q in (tilt @ Euler((0, math.radians(a), 0)).to_matrix() @ tilt.inverted()).to_euler()); first = m.count()
    for i in range(12):
        k = first if i % 3 == 0 else first + 1
        if i < 2: g = frame(c, (10, 0, 0)); turned = lambda u, y, q, a=math.radians(i * 30): g.point(u * math.cos(a) + q * math.sin(a), y, q * math.cos(a) - u * math.sin(a)); m.hull('whiteround' if i else 'oldochre', [turned(u, u * .26 + t, q) for q, u in ((.28, -.062), (.28, .062), (.95, .180), (.95, -.180)) for t in (-.006, .006)], part=w, sym=False)
        else: m.repeat(k, rot=about((i - (k - first)) * 30), about=c, last=k + 1)
    f = frame(c, (10, 0, 0)); m.lathe('dark', [(0, -.08), (.10, -.07), (.125, .0), (.10, .07), (0, .11)], part=w, sides=12, sym=False, **f((0, 0, 0), (-90, 0, 0)))
    for q in (.52, .88): m.tube('steel', [f.point(math.cos(a) * q, -.06, math.sin(a) * q) for a in np.linspace(0, 2 * math.pi, 19)], .018, sides=5, part=w, sym=False)
    for a in range(0, 180, 60): m.box('steel', (.035, .03, 1.80), part=w, sym=False, **f((0, -.06, 0), (0, a + 15, 0)))
    # trough
    x, y = .98, -.30; m.lathe('cast', [(.50, 0), (.52, .03), (.52, .36), (.50, .39), (.44, .39), (.42, .36), (.42, .20)], (x, y, 0), sides=18, sym=False, smooth=30); m.cyl('water', .43, .01, (x, y, .30), sides=18, sym=False); pipe(m, 'steel', [(.05, 0, .40), (.62, -.16, .40), (.62, -.16, .52), (.84, -.26, .52), (.86, -.27, .40)], .03, .06, sides=7, sym=False)
    for a, s in ((-.55, .16), (-.75, .12), (.95, .15), (1.42, .10)): rock(m, 'rock', (a, .75 - abs(a) * .3, s * .2), (s * 1.4, s, s * .9), (0, 0, a * 90), corners=5, bevel=0)
    return m


def ne_skeleton():
    """Bones of a giant beast, half in the ground: skull with horns, spine, ribs."""
    m = Old('ne_skeleton', PALETTE, 34); spine = [V((0, y, z)) for y, z in ((-1.78, -.02), (-1.50, .16), (-1.18, .42), (-.80, .66), (-.40, .82), (0, .88), (.38, .80), (.68, .62), (.92, .46))]
    def along(q): q = q * (len(spine) - 1); i = min(int(q), len(spine) - 2); a, b, c, d = (spine[max(0, min(len(spine) - 1, i + k))] for k in (-1, 0, 1, 2)); t = q - i; return b + (c - a) * .5 * t + (a * 2 - b * 5 + c * 4 - d) * .5 * t * t + (b * 3 - a - c * 3 + d) * .5 * t ** 3
    n = 17
    for i in range(n):
        q = (i + .5) / n; p = along(q); d = (along(min(1, q + .02)) - along(max(0, q - .02))).normalized(); up = V((1, 0, 0)).cross(d); up = up if up.z > 0 else -up; s = .55 + .55 * math.sin(math.pi * min(1, q * 1.05)); put = lambda x, y, z: p + V((x, 0, 0)) * s + d * y * s + up * z * s
        m.hull('bone', [put(x * a, y, z) for a in (-1, 1) for x, y, z in ((.075, -.058, -.04), (.075, .058, -.04), (.085, -.050, .05), (.085, .050, .05), (.045, -.058, .09), (.045, .058, .09))], smooth=50); m.hull('bone', [put(x * a, y, z) for a in (-1, 1) for x, y, z in ((.022, -.045, .07), (.022, .045, .07), (.012, -.085, .24), (.012, -.03, .25))], smooth=40)
        if .25 < q < .80: m.hull('bone', [put(x, y, z) for x, y, z in ((.06, -.03, .02), (.06, .03, .02), (.06, 0, .06), (.18, -.045, .07), (.18, .0, .07))], mirror=True, smooth=40)
    for i in range(8):
        q = .28 + i * .072; p = along(q); w = .50 + .26 * math.sin(math.pi * (i + 1) / 9); a = (p.x + .06, p.y, p.z + .01); b = (w * .80, p.y + .10, -.07)
        for s in (1, -1):
            if (i, s) in ((2, 1), (6, -1)): m.horn('bone', (s * a[0], a[1], a[2]), (s * w * 1.02, p.y + .04, p.z * .66), (s * .10, 0, .10), .056, .030, sides=6, steps=4, flat=.62, sym=False); continue
            m.horn('bone', (s * a[0], a[1], a[2]), (s * b[0], b[1], b[2]), (s * w * .52, -.03, .20), .058, .022, sides=5, steps=6, power=.7, flat=.62, sym=False)
    m.horn('bone', (.96, .10, .02), (.74, .58, .03), (.10, 0, .03), .045, .02, sides=6, steps=4, flat=.7, sym=False)
    # skull
    f = frame((0, .96, .30), (-13, 0, 0)); ring = lambda y, w, lo, hi: [f.point(x * w, y, lo + (hi - lo) * z) for x, z in ((1, .45), (.86, .80), (.42, 1), (-.42, 1), (-.86, .80), (-1, .45), (-.78, .05), (.78, .05))]
    m.loft('bone', [ring(-.06, .14, .02, .20), ring(.02, .29, -.06, .34), ring(.16, .335, -.10, .38), ring(.32, .27, -.12, .30), ring(.50, .20, -.13, .19), ring(.70, .165, -.14, .11), ring(.84, .12, -.14, .05), ring(.90, .06, -.12, -.01)], smooth=48)
    m.hull('dark', [f.point(x, y, z) for x, y, z in ((.27, .20, .20), (.24, .33, .17), (.29, .20, .06), (.25, .34, .05), (.315, .26, .12), (.20, .27, .13))], mirror=True); m.hull('bone', [f.point(x, y, z) for x, y, z in ((.16, .12, .36), (.31, .12, .26), (.18, .40, .26), (.27, .38, .20), (.20, .14, .42), (.33, .15, .30), (.20, .40, .29))], mirror=True, smooth=40, bevel=.008); m.hull('dark', [f.point(x, y, z) for x, y, z in ((.03, .62, .14), (.09, .66, .11), (.03, .76, .095), (.07, .77, .07), (.05, .70, .13))], mirror=True)
    m.horn('bone', f.point(.24, .06, .28), f.point(.66, .62, .52), tuple(V(f.point(.20, -.10, .06)) - V(f.point(0, 0, 0))), .095, .008, sides=8, steps=7, mirror=True); m.horn('bone', f.point(.0, .60, .13), f.point(.0, .74, .40), (0, -.05, 0), .060, .008, sides=7, steps=4)
    for i, y in enumerate((.44, .54, .64, .74)): m.cyl('bone', .026, .11 - .01 * i, f.point(.185 - .02 * i, y, -.10), r2=.004, sides=5, mirror=True, rot=(180 - 13, 0, 0))
    m.horn('bone', (.40, 1.22, .02), (.16, 1.80, .03), (.10, 0, .02), .060, .035, sides=6, steps=5, flat=.8, sym=False)
    rubble(m, 'rock', 9, .80, 1.10, (.08, .18), 13); return m


MODELS = {'ne_ore_1': (ne_ore_1, 512), 'ne_ore_2': (ne_ore_2, 512), 'ne_ore_3': (ne_ore_3, 512), 'ne_crystal_1': (ne_crystal_1, 512), 'ne_crystal_2': (ne_crystal_2, 512), 'ne_crystal_3': (ne_crystal_3, 512), 'ne_crate': (ne_crate, 512),
          'ne_derrick': (ne_derrick, 1024), 'ne_hospital': (ne_hospital, 1024), 'ne_bunker': (ne_bunker, 768), 'ne_depot': (ne_depot, 1024), 'ne_airport': (ne_airport, 1024),
          'ne_container': (ne_container, 512), 'ne_container_open': (ne_container_open, 512), 'ne_barrels': (ne_barrels, 512), 'ne_crates': (ne_crates, 512), 'ne_truck': (ne_truck, 512),
          'ne_wreck': (ne_wreck, 512), 'ne_ruin_1': (ne_ruin_1, 512), 'ne_ruin_2': (ne_ruin_2, 512),
          'ne_pylon': (ne_pylon, 512), 'ne_tower': (ne_tower, 512), 'ne_barrier': (ne_barrier, 512), 'ne_pipes': (ne_pipes, 512), 'ne_windmill': (ne_windmill, 512), 'ne_skeleton': (ne_skeleton, 512)}

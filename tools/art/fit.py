"""Turns a generated model into a game model (runs inside Blender).

usage: blender -b -P fit.py -- <raw dir> <out dir> <id>...      ids are entries of models.py

raw .glb -> weld -> turn and scale -> fewer triangles -> own unwrap -> colour, surface and shade baked from the raw model
-> team colour and glow found by hue -> moving parts cut out along boxes -> <out>/<id>.npz, _colour.png, _surface.png, _mask.png, _plan.jpg

Frame: metres, x right, y forward, z up, standing on z = 0.
"""
import json, math, os, sys
import bpy, bmesh, numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
from kit import corner_normals
from models import MODELS, FACTIONS


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def activate(o):
    bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active = o


def load(path, spec):
    """The raw model as one welded object, front towards +y, standing on the ground."""
    bpy.ops.import_scene.gltf(filepath=path)
    parts = [o for o in bpy.context.scene.objects if o.type == 'MESH']
    activate(parts[0])
    for o in parts: o.select_set(True)
    if len(parts) > 1: bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active; o.name = 'raw'
    o.data.transform(o.matrix_world); o.parent = None; o.matrix_world = Matrix()
    for other in [q for q in bpy.context.scene.objects if q != o]: bpy.data.objects.remove(other)
    o.data.transform(Matrix.Rotation(math.radians(spec.get('turn', 0)), 4, 'Z'))
    co = points(o.data); low, high = co.min(0), co.max(0); size = high - low
    axis = 'xyz'.index(spec.get('along', 'y')); k = spec['size'] / size[axis]
    o.data.transform(Matrix.Scale(k, 4) @ Matrix.Translation(Vector((-(low[0] + high[0]) / 2, -(low[1] + high[1]) / 2, -low[2]))))
    sx, sy, sz = spec.get('stretch', (1, 1, 1)); o.data.transform(Matrix.Diagonal((sx, sy, sz, 1)))
    return o


def points(me):
    co = np.empty(len(me.vertices) * 3); me.vertices.foreach_get('co', co); return co.reshape(-1, 3)


def fewer(raw, faces, drop):
    me = raw.data.copy(); o = bpy.data.objects.new('low', me); bpy.context.collection.objects.link(o)
    bm = bmesh.new(); bm.from_mesh(me); bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-4)
    # loose crumbs
    seen, islands = set(), []
    for v in bm.verts:
        if v in seen: continue
        stack, island = [v], []
        seen.add(v)
        while stack:
            q = stack.pop(); island.append(q)
            for e in q.link_edges:
                w = e.other_vert(q)
                if w not in seen: seen.add(w); stack.append(w)
        islands.append(island)
    small = [v for island in islands if max((a.co - island[0].co).length for a in island) < drop for v in island]
    bmesh.ops.delete(bm, geom=small, context='VERTS'); bm.to_mesh(me); bm.free()
    activate(o); m = o.modifiers.new('d', 'DECIMATE'); m.ratio = min(1, faces / max(len(me.polygons), 1)); m.use_collapse_triangulate = True
    bpy.ops.object.modifier_apply(modifier='d')
    return o


def cut(o, spec):
    """Cuts along the boxes of the moving parts; returns a part number for every face."""
    me = o.data; bm = bmesh.new(); bm.from_mesh(me); layer = bm.faces.layers.int.new('part')
    for number, part in enumerate(spec.get('parts', []), 1):
        for box in part.get('boxes', []):
            low, high = Vector(box[0]), Vector(box[1])
            near = lambda f: all(max(v.co[i] for v in f.verts) > low[i] - 1e-5 and min(v.co[i] for v in f.verts) < high[i] + 1e-5 for i in range(3))
            for i in range(3):
                for side, at in ((-1, low[i]), (1, high[i])):
                    if abs(at) > 90: continue
                    faces = [f for f in bm.faces if near(f)]
                    if not faces: continue
                    normal = Vector((0, 0, 0)); normal[i] = side; place = Vector((0, 0, 0)); place[i] = at
                    geom = list({v for f in faces for v in f.verts}) + list({e for f in faces for e in f.edges}) + faces
                    bmesh.ops.bisect_plane(bm, geom=geom, plane_co=place, plane_no=normal, dist=1e-5)
            for f in bm.faces:
                c = f.calc_center_median()
                if all(low[i] < c[i] < high[i] for i in range(3)): f[layer] = number
    bmesh.ops.triangulate(bm, faces=bm.faces)
    # parts do not share points with what they leave
    edges = [e for e in bm.edges if len(e.link_faces) > 1 and len({f[layer] for f in e.link_faces}) > 1]
    bmesh.ops.split_edges(bm, edges=edges)
    bm.to_mesh(me); part = np.array([f[layer] for f in bm.faces]); bm.free()
    return part


def lids(o, part, spec):
    """Closes the holes that turning parts leave in what carries them."""
    me = o.data; bm = bmesh.new(); bm.from_mesh(me); extra = []
    for number, p in enumerate(spec.get('parts', []), 1):
        if 'lid' not in p: continue
        x, y, z, r = p['lid']; ring = [bm.verts.new((x + r * math.cos(a), y + r * math.sin(a), z)) for a in np.linspace(0, 2 * math.pi, 14, endpoint=False)]
        f = bm.faces.new(ring); f.normal_update()
        if f.normal.z < 0: f.normal_flip()
        extra.append(f)
    if extra: bmesh.ops.triangulate(bm, faces=extra)
    count = len(bm.faces) - len(part); bm.to_mesh(me); bm.free()
    return np.r_[part, np.zeros(count, int)], count


def unwrap(o, size):
    activate(o); me = o.data
    while me.uv_layers: me.uv_layers.remove(me.uv_layers[0])
    me.uv_layers.new(name='own')
    bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.smart_project(angle_limit=math.radians(62), island_margin=0, area_weight=.2, correct_aspect=True, scale_to_bounds=False)
    bpy.ops.uv.select_all(action='SELECT'); bpy.ops.uv.average_islands_scale()
    bpy.ops.uv.pack_islands(rotate=True, margin_method='FRACTION', margin=3 / size)
    bpy.ops.object.mode_set(mode='OBJECT')
    uv = np.empty(len(me.loops) * 2); me.uv_layers.active.data.foreach_get('uv', uv); return uv.reshape(-1, 3, 2)


def bake(raw, low, size, reach, samples):
    """Colour, then roughness / metal / shade, read off the raw surface."""
    sc = bpy.context.scene; sc.render.engine = 'CYCLES'; sc.cycles.device = 'CPU'; sc.cycles.samples = samples; sc.cycles.use_denoising = False
    floor = bpy.data.meshes.new('floor'); floor.from_pydata([(-30, -30, -.01), (30, -30, -.01), (30, 30, -.01), (-30, 30, -.01)], [], [[0, 1, 2, 3]])
    bpy.context.collection.objects.link(bpy.data.objects.new('floor', floor))
    emit = {}
    for mat in raw.data.materials:
        t = mat.node_tree; n, l = t.nodes, t.links; b = next(q for q in n if q.type == 'BSDF_PRINCIPLED'); out = next(q for q in n if q.type == 'OUTPUT_MATERIAL')
        e = n.new('ShaderNodeEmission'); l.new(e.outputs[0], out.inputs[0])
        def source(name):
            s = b.inputs[name]; return s.links[0].from_socket if s.links else s.default_value
        ao = n.new('ShaderNodeAmbientOcclusion'); ao.samples = 12; ao.inputs['Distance'].default_value = reach * 14
        pack = n.new('ShaderNodeCombineColor')
        for i, s in enumerate((source('Roughness'), source('Metallic'), ao.outputs['AO'])):
            if isinstance(s, bpy.types.NodeSocket): l.new(s, pack.inputs[i])
            else: pack.inputs[i].default_value = s
        emit[mat.name] = (e, [source('Base Color'), pack.outputs[0]])
    target = bpy.data.materials.new('low'); target.use_nodes = True; low.data.materials.clear(); low.data.materials.append(target)
    low.data.polygons.foreach_set('material_index', np.zeros(len(low.data.polygons), int)); node = target.node_tree.nodes.new('ShaderNodeTexImage')
    layers = []
    for i in range(2):
        image = bpy.data.images.new(f'p{i}', size, size, float_buffer=True); image.colorspace_settings.name = 'Non-Color'; node.image = image; target.node_tree.nodes.active = node
        for mat in raw.data.materials:
            e, s = emit[mat.name]
            if isinstance(s[i], bpy.types.NodeSocket): mat.node_tree.links.new(s[i], e.inputs[0])
            else: e.inputs[0].default_value = s[i]
        bpy.ops.object.select_all(action='DESELECT'); raw.select_set(True); low.select_set(True); bpy.context.view_layer.objects.active = low
        bpy.ops.object.bake(type='EMIT', use_selected_to_active=True, cage_extrusion=reach, max_ray_distance=reach * 2.5, margin=8, use_clear=True)
        px = np.empty(size * size * 4, np.float32); image.pixels.foreach_get(px); layers.append(np.clip(px.reshape(size, size, 4)[::-1, :, :3], 0, 1))
    return layers


def hsv(rgb):
    high, low = rgb.max(-1), rgb.min(-1); d = np.maximum(high - low, 1e-6); r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    h = np.where(high == r, ((g - b) / d) % 6, np.where(high == g, (b - r) / d + 2, (r - g) / d + 4)) * 60
    return h, (high - low) / np.maximum(high, 1e-6), high


def ramp(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)


def by_hue(h, s, v, rule):
    """1 where a colour lies in the rule's hue range (degrees, half width) and is saturated and bright enough."""
    centre, width, sat, value = rule; away = np.abs((h - centre + 180) % 360 - 180)
    return ramp(away, width * 1.35, width * .8) * ramp(s, sat * .7, sat * 1.1) * ramp(v, value * .75, value * 1.05)


def masks(colour, faction, spec):
    """Finds the marker colour of the team panels and the glowing places; returns neutral paint, team and glow."""
    rules = FACTIONS[faction]; srgb = np.where(colour <= .0031308, colour * 12.92, 1.055 * np.maximum(colour, 1e-6) ** (1 / 2.4) - .055)
    h, s, v = hsv(srgb); team = by_hue(h, s, v, spec.get('team', rules['team'])); glow = by_hue(h, s, v, spec.get('glow', rules['glow'])) * (1 - team)
    grey = v * .62 + srgb.mean(-1) * .38; shade = grey / max(np.median(grey[team > .8]), .2) if (team > .8).any() else grey
    paint = np.clip(shade * .80, .05, 1)[..., None] * [1, 1, 1]
    # a hint of the marker colour bleeds into its neighbours
    near = by_hue(h, s, v, (rules['team'][0], rules['team'][1] * 1.3, rules['team'][2] * .32, .05)); calm = srgb + (grey[..., None] * .92 - srgb) * near[..., None] * .8
    return np.clip(calm + (paint - calm) * team[..., None], 0, 1), team, glow


def plan(o, spec, path):
    """Top, side and front view with a grid of 0.25 m, for finding the boxes."""
    sc = bpy.context.scene; sc.render.engine = 'BLENDER_WORKBENCH'; sc.display.shading.light = 'STUDIO'; sc.display.shading.color_type = 'TEXTURE'; sc.display.shading.show_cavity = True
    sc.render.resolution_x = sc.render.resolution_y = 640; sc.render.film_transparent = False; sc.world = bpy.data.worlds.new('w')
    co = points(o.data); low, high = co.min(0), co.max(0); c = (low + high) / 2; span = float((high - low).max()) * 1.08
    cam = bpy.data.cameras.new('c'); cam.type = 'ORTHO'; cam.ortho_scale = span; eye = bpy.data.objects.new('c', cam); bpy.context.collection.objects.link(eye); sc.camera = eye
    shots = []
    for name, d, up in (('top', (0, 0, 1), 'Y'), ('side', (1, 0, 0), 'Z'), ('front', (0, 1, 0), 'Z')):
        d = Vector(d); eye.location = Vector(c) + d * 20; eye.rotation_euler = d.to_track_quat('Z', 'Y').to_euler() if name != 'top' else (0, 0, 0)
        if name == 'side': eye.rotation_euler = (math.pi / 2, 0, math.pi / 2)
        if name == 'front': eye.rotation_euler = (math.pi / 2, 0, math.pi)
        sc.render.filepath = f'{path}_{name}.png'; bpy.ops.render.render(write_still=True); shots.append(sc.render.filepath)
    return shots, c, span


def main(raw_dir, out_dir, names):
    os.makedirs(out_dir, exist_ok=True)
    for name in names:
        spec = MODELS[name]; reset(); raw = load(f'{raw_dir}/{spec["raw"]}.glb', spec); size = spec.get('atlas', 1024); extent = float(np.ptp(points(raw.data), axis=0).max())
        low = fewer(raw, spec.get('faces', 7000), extent * .02); part = cut(low, spec); uv = unwrap(low, size)
        colour, surface = bake(raw, low, size, extent * .012, spec.get('samples', 6))
        paint, team, glow = masks(colour, spec['faction'], spec)
        me = low.data; co = points(me); tri = np.array([list(f.vertices) for f in me.polygons]); normal = corner_normals(co, tri, spec.get('smooth', 40))
        a3 = np.linalg.norm(np.cross(co[tri[:, 1]] - co[tri[:, 0]], co[tri[:, 2]] - co[tri[:, 0]]), axis=1).sum(); e = uv[:, 1:] - uv[:, :1]; a2 = np.abs(e[:, 0, 0] * e[:, 1, 1] - e[:, 0, 1] * e[:, 1, 0]).sum()
        print(f'FIT {name}: {len(tri)} triangles, box {np.round(np.ptp(co, axis=0), 2).tolist()} m, {math.sqrt(a2 / a3) * size:.0f} texels per metre, filled {a2 / 2:.2f}, team {team.mean():.3f}, glow {glow.mean():.3f}')
        byte = lambda a: np.clip(a * 255 + .5, 0, 255).astype(np.uint8)
        np.savez_compressed(f'{out_dir}/{name}.npz', position=co[tri].reshape(-1, 3).astype(np.float32), normal=normal.astype(np.float32), uv=uv.reshape(-1, 2).astype(np.float32), part=np.repeat(part, 3).astype(np.uint8),
                            colour=byte(paint), surface=byte(surface), mask=byte(np.dstack([team, glow, team * 0])))
        mat = bpy.data.materials['low']; image = bpy.data.images.new('show', size, size); rgba = np.dstack([paint, np.ones_like(team)])[::-1].astype(np.float32); image.pixels.foreach_set(rgba.reshape(-1)); mat.node_tree.nodes['Image Texture'].image = image
        raw.hide_render = True; bpy.data.objects['floor'].hide_render = True
        shots, centre, span = plan(low, spec, f'{out_dir}/{name}'); json.dump(dict(shots=shots, centre=list(map(float, centre)), span=span), open(f'{out_dir}/{name}.plan.json', 'w'))


if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--') + 1:]; main(args[0], args[1], args[2:])

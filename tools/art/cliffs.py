"""Pieces of rock wall from Poly Haven scans (CC0), bent over the edge of high ground -> assets/terrain/cliffs.glb

blender -b -P cliffs.py -- <scans dir> <out.glb>       scans dir holds <id>/<id>.gltf
A piece stands in front of a step of 2.4 m: x along the wall, -y out of it, z up from the lower ground, y 0 where the
ground is half way up. Its sides, its foot and its tail lie inside the ground. Vertex colour: alpha is the light that
reaches the point.
"""
import math, os, sys
import bpy, numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb

scans, out = sys.argv[sys.argv.index('--') + 1:]
WIDTH, TRIANGLES = 3.1, 1300
# name, scan, middle of the window from left to right (0..1), strength of the relief, turned upside down
WALLS = [('wall_a', 'namaqualand_cliff_01', .26, 1.0, 0), ('wall_b', 'namaqualand_cliff_01', .73, 1.0, 0), ('wall_c', 'namaqualand_cliff_02', .24, 1.25, 0),
         ('wall_d', 'namaqualand_cliff_02', .50, 1.25, 0), ('wall_e', 'namaqualand_cliff_02', .73, 1.25, 0), ('wall_f', 'rock_face_01', .50, 1.4, 0),
         ('wall_g', 'rock_face_02', .50, 1.4, 0), ('wall_h', 'mountainside', .50, 1.3, 0)]
# depth into the hill and height, from below the foot over the edge into the plateau
PROFILE = np.array([(-.70, -.50), (-.58, .08), (-.45, .68), (-.29, 1.28), (-.12, 1.86), (.10, 2.30), (.46, 2.47), (.92, 2.42), (1.35, 2.08)])
REACH = 1.0  # nothing stands further out of the wall: WALL_REACH_M in src/terrain/scatter.rs


def curve(points, count=400):
    """Catmull-Rom through the points, evenly spaced: places, normals (out of the hill), length"""
    p = np.vstack([2 * points[0] - points[1], points, 2 * points[-1] - points[-2]])
    fine = []
    for i in range(1, len(p) - 2):
        t = np.linspace(0, 1, 60, endpoint=False)[:, None]
        a, b, c, d = p[i - 1:i + 3]
        fine.append(.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t ** 2 + (3 * b - a - 3 * c + d) * t ** 3))
    fine = np.vstack(fine + [points[-1:]])
    way = np.r_[0, np.cumsum(np.linalg.norm(np.diff(fine, axis=0), axis=1))]
    even = np.linspace(0, way[-1], count)
    place = np.stack([np.interp(even, way, fine[:, k]) for k in range(2)], 1)
    ahead = np.gradient(place, axis=0)
    ahead /= np.linalg.norm(ahead, axis=1)[:, None]
    return place, np.stack([-ahead[:, 1], ahead[:, 0]], 1), way[-1]


def smooth(t):
    t = np.clip(t, 0, 1)
    return t * t * (3 - 2 * t)


def soften(grid, sigma):
    """Blurs a grid; empty cells (nan) take what lies around them."""
    r = int(sigma * 3)
    k = np.exp(-.5 * (np.arange(-r, r + 1) / sigma) ** 2)
    known = np.isfinite(grid)
    value, weight = np.where(known, grid, 0), known.astype(float)
    for axis in (0, 1):
        run = lambda a: np.apply_along_axis(lambda v: np.convolve(np.pad(v, r, 'reflect'), k, 'valid'), axis, a)
        value, weight = run(value), run(weight)
    return value / np.maximum(weight, 1e-6)


def look_up(grid, u, v):
    h, w = grid.shape
    x, y = np.clip(u * w - .5, 0, w - 1.001), np.clip(v * h - .5, 0, h - 1.001)
    i, j = x.astype(int), y.astype(int)
    fx, fy = x - i, y - j
    return (grid[j, i] * (1 - fx) + grid[j, i + 1] * fx) * (1 - fy) + (grid[j + 1, i] * (1 - fx) + grid[j + 1, i + 1] * fx) * fy


places, normals_of_profile, LENGTH = curve(PROFILE)
golden = [Vector((math.cos(i * 2.39996) * math.sqrt(1 - z * z), math.sin(i * 2.39996) * math.sqrt(1 - z * z), z)) for i in range(128) for z in [1 - (i + .5) / 128]]
pieces = {}
for name, scan, middle, strength, turned in WALLS:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=f'{scans}/{scan}/{scan}.gltf')
    points, faces = [], []
    for o in [o for o in bpy.context.scene.objects if o.type == 'MESH']:
        first = sum(map(len, points))
        o.data.calc_loop_triangles()
        points.append(np.array([o.matrix_world @ v.co for v in o.data.vertices]))
        faces.append(np.array([t.vertices for t in o.data.loop_triangles]) + first)
    points, faces = np.vstack(points), np.vstack(faces)
    if turned:
        points[:, [0, 2]] *= -1
    low, high = points.min(0), points.max(0)
    # How the sheet leans gives its length from foot to top, and with it the scale.
    lean = np.polyfit(points[:, 2], points[:, 1], 1)[0]
    scale = LENGTH / ((high[2] - low[2]) * math.hypot(1, lean) * .96)
    width = WIDTH / scale
    centre = low[0] + middle * (high[0] - low[0])
    centre = np.clip(centre, low[0] + width / 2, high[0] - width / 2) if width < high[0] - low[0] else (low[0] + high[0]) / 2
    left, right = max(centre - width / 2, low[0]), min(centre + width / 2, high[0])
    inside = (points[:, 0] > left) & (points[:, 0] < right)
    faces = faces[inside[faces].all(1)]
    used, faces = np.unique(faces, return_inverse=True)
    points, faces = points[used], faces.reshape(-1, 3)
    u = (points[:, 0] - left) / (right - left)
    # The lower and the upper edge of the scan are ragged: every column is stretched to the whole length.
    columns = 48
    which = np.clip((u * columns).astype(int), 0, columns - 1)
    edge = lambda q: soften(np.array([[np.percentile(points[which == c, 2], q) if (which == c).any() else np.nan for c in range(columns)]] * 3), 3.0)[1]
    foot, top = (np.interp(u * columns - .5, np.arange(columns), edge(q)) for q in (1.5, 98.5))
    v = np.clip((points[:, 2] - foot) / (top - foot), 0, 1)
    # What stands out of the smooth face is the relief.
    cells = 56
    i, j = np.clip((u * cells).astype(int), 0, cells - 1), np.clip((v * cells).astype(int), 0, cells - 1)
    total, count = np.zeros((cells, cells)), np.zeros((cells, cells))
    np.add.at(total, (j, i), points[:, 1]); np.add.at(count, (j, i), 1)
    face = soften(np.where(count > 0, total / np.maximum(count, 1), np.nan), cells * .17)
    relief = -(points[:, 1] - look_up(face, u, v)) * scale * strength / math.hypot(1, lean)
    relief = np.clip(relief, -.45, .75)
    side = smooth(u / .20) * smooth((1 - u) / .20)
    ends = smooth(v / .10) * smooth((1 - v) / .16)
    rim = 1 - .55 * smooth((v - .58) / .16)
    relief = relief * side * rim * (.35 + .65 * ends) - .62 * (1 - side) - .10 * (1 - smooth((1 - v) / .12))
    at = v * (len(places) - 1)
    base = np.stack([np.interp(at, np.arange(len(places)), places[:, k]) for k in range(2)], 1)
    lift = np.stack([np.interp(at, np.arange(len(places)), normals_of_profile[:, k]) for k in range(2)], 1)
    placed = base + lift * relief[:, None]
    bent = np.stack([(u - .5) * (right - left) * scale, np.maximum(placed[:, 0], -REACH), placed[:, 1]], 1)
    mesh = bpy.data.meshes.new(name); mesh.from_pydata(bent.tolist(), [], faces.tolist()); mesh.validate(); mesh.update()
    dense = bpy.data.objects.new(name, mesh); bpy.context.collection.objects.link(dense)
    # The front of every face looks out of the hill.
    out_of = np.mean([p.normal.y for p in mesh.polygons])
    if out_of > 0:
        mesh.flip_normals()
    small = dense.copy(); small.data = mesh.copy(); bpy.context.collection.objects.link(small)
    bpy.ops.object.select_all(action='DESELECT'); small.select_set(True); bpy.context.view_layer.objects.active = small
    bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.remove_doubles(threshold=1e-4); bpy.ops.object.mode_set(mode='OBJECT')
    m = small.modifiers.new('d', 'DECIMATE'); m.ratio = min(1, TRIANGLES / len(small.data.polygons)); m.use_collapse_triangulate = True
    bpy.ops.object.modifier_apply(modifier='d')
    spots = np.array([p.co for p in small.data.vertices]); triangles = np.array([list(p.vertices) for p in small.data.polygons])
    tree = BVHTree.FromObject(dense, bpy.context.evaluated_depsgraph_get())
    normals, light = [], []
    for p, own in zip(spots, [q.normal for q in small.data.vertices]):
        n = Vector(own) * .5
        for _, normal, _, _ in tree.find_nearest_range(Vector(p), .07)[:40]: n += normal / 20
        n.normalize(); normals.append(n)
        start, open_to = Vector(p) + n * .02, []
        for d in golden:
            for ray in (d, Vector((d.x, d.y, -d.z))):
                if ray.dot(n) > .05:
                    ground = ray.z < 0 and start.z > 0 and start.z / -ray.z < 1.6
                    open_to.append(0 if ground or tree.ray_cast(start, ray, 1.6)[0] is not None else 1)
        seen = sum(open_to) / max(len(open_to), 1)
        light.append(.20 + .80 * min(1, seen * 1.35))
    turn = lambda a: np.asarray(a)[:, [0, 2, 1]] * [1, 1, -1]
    pieces[name] = (triangles, {'POSITION': turn(spots), 'NORMAL': turn([tuple(n) for n in normals]), 'COLOR_0': np.c_[np.zeros((len(spots), 3)), light]})
    print(name, scan, 'scale', round(scale, 2), 'lean', round(lean, 2), 'faces', len(faces), '->', len(triangles), 'low', spots.min(0).round(2), 'high', spots.max(0).round(2), 'relief', np.percentile(relief, (2, 50, 98)).round(2))
glb.write(out, pieces)
print('wrote', out, os.path.getsize(out) // 1024, 'KB')

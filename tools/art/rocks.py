"""Boulders from Poly Haven scans (CC0) as small meshes for the ground material.

blender -b -P rocks.py -- <scans dir> <out.glb>       scans dir holds <id>/<id>.gltf
Every rock is about 2 m wide, stands on z 0 and is sunk a little. Vertex colour: alpha is the light that reaches the point.
"""
import math, os, sys
import bpy, numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb

scans, out = sys.argv[sys.argv.index('--') + 1:]
# name, scan, triangles, which loose part of the scan (by size), turn upright
ROCKS = [('rock_a', 'namaqualand_boulder_02', 700, 0), ('rock_b', 'namaqualand_boulder_03', 800, 0), ('rock_c', 'namaqualand_boulder_04', 800, 0),
         ('rock_d', 'namaqualand_boulder_05', 600, 0), ('rock_e', 'namaqualand_boulder_06', 600, 0), ('rock_f', 'boulder_01', 700, 0),
         ('rock_g', 'rock_07', 500, 0), ('rock_h', 'rock_09', 400, 0), ('rock_i', 'rock_moss_set_01', 600, 1), ('rock_j', 'rock_moss_set_01', 500, 3)]
golden = [Vector((math.cos(i * 2.39996) * math.sqrt(1 - z * z), math.sin(i * 2.39996) * math.sqrt(1 - z * z), z)) for i in range(96) for z in [1 - (i + .5) / 96]]

meshes = {}
for name, scan, budget, part in ROCKS:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=f'{scans}/{scan}/{scan}.gltf')
    parts = [o for o in bpy.context.scene.objects if o.type == 'MESH']
    for o in parts:
        o.data.transform(o.matrix_world); o.matrix_world = Matrix(); o.parent = None
    bpy.ops.object.select_all(action='DESELECT')
    for o in parts: o.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    if len(parts) > 1: bpy.ops.object.join()
    o = bpy.context.view_layer.objects.active
    bpy.ops.object.mode_set(mode='EDIT'); bpy.ops.mesh.select_all(action='SELECT'); bpy.ops.mesh.remove_doubles(threshold=1e-5)
    bpy.ops.mesh.separate(type='LOOSE'); bpy.ops.object.mode_set(mode='OBJECT')
    parts = sorted((p for p in bpy.context.scene.objects if p.type == 'MESH'), key=lambda p: -p.dimensions.length)
    high = parts[min(part, len(parts) - 1)]
    v = np.array([p.co for p in high.data.vertices]); low, top = v.min(0), v.max(0)
    size = 2 / max(top[0] - low[0], top[1] - low[1])
    high.data.transform(Matrix.Scale(size, 4) @ Matrix.Translation(-Vector(((low[0] + top[0]) / 2, (low[1] + top[1]) / 2, low[2] + (top[2] - low[2]) * .10))))
    print(name, scan, 'parts', len(parts), 'faces', len(high.data.polygons), 'height', round((top[2] - low[2]) * size, 2))
    rock = high.copy(); rock.data = high.data.copy(); bpy.context.collection.objects.link(rock)
    bpy.context.view_layer.objects.active = rock; bpy.ops.object.select_all(action='DESELECT'); rock.select_set(True)
    m = rock.modifiers.new('d', 'DECIMATE'); m.ratio = min(1, budget / len(high.data.polygons)); m.use_collapse_triangulate = True
    bpy.ops.object.modifier_apply(modifier='d')
    points = np.array([p.co for p in rock.data.vertices]); faces = np.array([list(p.vertices) for p in rock.data.polygons])
    dense = BVHTree.FromObject(high, bpy.context.evaluated_depsgraph_get())
    normals, light = [], []
    for p, own in zip(points, [q.normal for q in rock.data.vertices]):
        # normal of the scan around the point, so that the small mesh keeps its relief
        n = Vector(own) * .4
        for _, normal, _, _ in dense.find_nearest_range(Vector(p), .09)[:40]: n += normal / 20
        n.normalize(); normals.append(n)
        at = Vector(p) + n * .03
        seen = [1 if dense.ray_cast(at, d, 1.5)[0] is None else 0 for d in golden if d.dot(n) > .05]
        light.append(.25 + .75 * (sum(seen) / max(len(seen), 1)) * min(1, .55 + max(p[2], 0) * 1.4))
    turn = lambda a: np.asarray(a)[:, [0, 2, 1]] * [1, 1, -1]
    colour = np.c_[np.zeros((len(points), 3)), light]
    meshes[name] = (faces, {'POSITION': turn(points), 'NORMAL': turn([tuple(n) for n in normals]), 'COLOR_0': colour})
glb.write(out, meshes)
print('wrote', out, os.path.getsize(out) // 1024, 'KB', {n: len(f) for n, (f, _) in meshes.items()})

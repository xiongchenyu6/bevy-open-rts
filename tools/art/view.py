"""Shows built models the way the game camera sees them: blender -b -P view.py -- <model dir> <out.png> [--px 90] [--team '#c22f2f'] [--ground '#a97a50'] [--turns 215,35] [--pose turret=40,gun=12,travel=.3,gait=.25,work=1.3,open=1,recoil=1] <id>..."""
import argparse, json, math, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import motion
import bpy, numpy as np
from mathutils import Vector

a = argparse.ArgumentParser(); a.add_argument('dir'); a.add_argument('out'); a.add_argument('ids', nargs='+'); a.add_argument('--px', type=float, default=90); a.add_argument('--team', default='#b3262a')
a.add_argument('--ground', default='#a08060'); a.add_argument('--turns', default='215,35'); a.add_argument('--columns', type=int, default=4); a.add_argument('--tilt', type=float, default=55); a.add_argument('--clay', action='store_true'); a.add_argument('--samples', type=int, default=12); a.add_argument('--pose', default='')
a = a.parse_args(sys.argv[sys.argv.index('--') + 1:])
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene


def srgb(text):
    c = [int(text[i:i + 2], 16) / 255 for i in (1, 3, 5)]; return tuple(x / 12.92 if x <= .04045 else ((x + .055) / 1.055) ** 2.4 for x in c)


def material(name):
    mat = bpy.data.materials.new(name); mat.use_nodes = True; n, l = mat.node_tree.nodes, mat.node_tree.links; b = n['Principled BSDF']
    if a.clay: b.inputs['Base Color'].default_value = (.5, .5, .5, 1); b.inputs['Roughness'].default_value = .7; return mat
    def image(kind, colour):
        t = n.new('ShaderNodeTexImage'); t.image = bpy.data.images.load(f'{a.dir}/{name}_{kind}.png'); t.image.colorspace_settings.name = 'sRGB' if colour else 'Non-Color'; s = n.new('ShaderNodeSeparateColor'); l.new(t.outputs[0], s.inputs[0]); return t, s
    colour, _ = image('colour', True); _, surface = image('surface', False); _, mask = image('mask', False)
    team = n.new('ShaderNodeMix'); team.data_type = 'RGBA'; team.blend_type = 'MULTIPLY'; l.new(mask.outputs[0], team.inputs[0]); l.new(colour.outputs[0], team.inputs[6]); team.inputs[7].default_value = (*srgb(a.team), 1)
    shade = n.new('ShaderNodeMix'); shade.data_type = 'RGBA'; shade.blend_type = 'MULTIPLY'; shade.inputs[0].default_value = .55; l.new(team.outputs[2], shade.inputs[6]); l.new(surface.outputs[2], shade.inputs[7])
    l.new(shade.outputs[2], b.inputs['Base Color']); l.new(surface.outputs[0], b.inputs['Roughness']); l.new(surface.outputs[1], b.inputs['Metallic']); l.new(colour.outputs[0], b.inputs['Emission Color'])
    glow = n.new('ShaderNodeMath'); glow.operation = 'MULTIPLY'; glow.inputs[1].default_value = 5; l.new(mask.outputs[1], glow.inputs[0]); l.new(glow.outputs[0], b.inputs['Emission Strength']); return mat


pose = {k: float(v) for k, v in (q.split('=') for q in a.pose.split(',') if q)}
turns = [float(t) for t in a.turns.split(',')]; items = [(name, t) for name in a.ids for t in turns]; cells = []
for name, turn in items:
    d = np.load(f'{a.dir}/{name}.npz'); uv = d['uv']; p, nor = motion.apply(json.loads(str(d['parts'])), d['position'], d['normal'], d['part'], d['side'], pose); me = bpy.data.meshes.new(name); count = len(p) // 3
    me.from_pydata(p.tolist(), [], np.arange(len(p)).reshape(-1, 3).tolist()); me.uv_layers.new().data.foreach_set('uv', uv.reshape(-1)); me.polygons.foreach_set('use_smooth', [True] * count); me.normals_split_custom_set(nor.tolist())
    me.materials.append(bpy.data.materials.get(name) or material(name)); o = bpy.data.objects.new(name, me); bpy.context.collection.objects.link(o); o.rotation_euler.z = math.radians(turn); cells.append((o, float(np.linalg.norm(p[:, :2], axis=1).max()), float(p[:, 2].max())))
cell = max(c[1] for c in cells) * 2 + .3; columns = min(a.columns, len(cells)); rows = math.ceil(len(cells) / columns); deep = cell * 1.1
for i, (o, _, _) in enumerate(cells): o.location = ((i % columns - (columns - 1) / 2) * cell, ((rows - 1) / 2 - i // columns) * deep, 0)
bpy.ops.mesh.primitive_plane_add(size=400); ground = bpy.context.object; g = bpy.data.materials.new('ground'); g.use_nodes = True; g.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value = (*srgb(a.ground), 1); g.node_tree.nodes['Principled BSDF'].inputs['Roughness'].default_value = .95; ground.data.materials.append(g)
sun = bpy.data.lights.new('sun', 'SUN'); sun.energy = 4.2; sun.color = (1, .90, .74); sun.angle = .01; s = bpy.data.objects.new('sun', sun); bpy.context.collection.objects.link(s); s.rotation_euler = Vector((.62, .34, -.72)).to_track_quat('-Z', 'Y').to_euler()
w = bpy.data.worlds.new('w'); sc.world = w; w.use_nodes = True; w.node_tree.nodes['Background'].inputs[0].default_value = (.55, .70, 1, 1); w.node_tree.nodes['Background'].inputs[1].default_value = .75
tilt = math.radians(a.tilt); cam = bpy.data.cameras.new('c'); cam.type = 'ORTHO'; e = bpy.data.objects.new('c', cam); bpy.context.collection.objects.link(e); sc.camera = e; d = Vector((0, -math.cos(tilt), math.sin(tilt))); top = max(c[2] for c in cells)
e.location = d * 60 + Vector((0, 0, top * .4)); e.rotation_euler = d.to_track_quat('Z', 'Y').to_euler(); width = columns * cell; height = rows * deep * math.sin(tilt) + top * math.cos(tilt)
sc.render.resolution_x = int(width * a.px); sc.render.resolution_y = int(height * a.px); cam.ortho_scale = max(width, height); sc.render.engine = 'CYCLES'; sc.cycles.device = 'CPU'; sc.cycles.samples = a.samples; sc.cycles.use_denoising = True
sc.view_settings.view_transform = 'AgX'; sc.view_settings.look = 'AgX - Medium High Contrast'; sc.render.filepath = a.out; bpy.ops.render.render(write_still=True)

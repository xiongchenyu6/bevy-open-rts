"""Simulates fire and smoke with Blender's gas solver and renders them frame by frame for the game.

  blender -b -P fire.py -- <work dir> <what> [--res 96] [--px 192] [--samples 48] [--frames 1,9,17]     what: blast, dirt, flame, puff

Every frame is seen from the height of the game camera and has three channels: r light of sun and sky on the smoke, g heat, b how much it hides.
`fire_sheet.py` puts the frames of all kinds on the sheet that `src/sprites.rs` reads."""
import argparse, math, os, shutil, sys
import bpy, numpy as np
from mathutils import Vector

a = argparse.ArgumentParser(); a.add_argument('dir'); a.add_argument('what'); a.add_argument('--res', type=int, default=96); a.add_argument('--px', type=int, default=192)
a.add_argument('--samples', type=int, default=48); a.add_argument('--frames', default=''); a.add_argument('--seed', type=int, default=1)
a = a.parse_args(sys.argv[sys.argv.index('--') + 1:])

# kind: domain (width, height), frames of the simulation that become pictures, picture width in metres, height of its middle
KINDS = {
    'blast': dict(box=(5.0, 5.2), end=72, take=[*range(1, 15), 16, 18, 20, 22, 25, 28, 31, 34, 38, 42, 46, 50, 54, 58, 62, 66, 69, 71], view=4.9, middle=1.5),
    'dirt': dict(box=(4.2, 4.0), end=50, take=[2, 3, 4, 5, 6, 8, 10, 12, 15, 18, 22, 26, 31, 36, 42, 48], view=4.2, middle=1.05),
    # The end of the flames goes over into their beginning.
    'flame': dict(box=(2.2, 3.6), end=110, take=[*range(62, 110, 2)], view=2.5, middle=1.0),
    'puff': dict(box=(3.4, 4.0), end=60, take=[5, 7, 9, 11, 13, 16, 19, 22, 25, 28, 32, 36, 40, 45, 50, 55], view=3.0, middle=1.25),
}
K = KINDS[a.what]; wide, high = K['box']; rnd = np.random.default_rng(a.seed)
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene; sc.render.fps = 30; sc.frame_start, sc.frame_end = 1, K['end']
cache = os.path.join(a.dir, 'cache_' + a.what); shutil.rmtree(cache, ignore_errors=True); os.makedirs(cache)


def body(kind, size, at, name):
    (bpy.ops.mesh.primitive_uv_sphere_add if kind == 'ball' else bpy.ops.mesh.primitive_cube_add)(location=at)
    o = bpy.context.object; o.name = name; o.scale = size; o.hide_render = name != 'domain'; bpy.ops.object.transform_apply(location=False, rotation=False, scale=True); return o


def keys(owner, path, rows, index=-1):
    for frame, value in rows:
        if index < 0: setattr(owner, path, value)
        else: getattr(owner, path)[index] = value
        owner.keyframe_insert(path, index=index, frame=frame)
    act = owner.id_data.animation_data.action
    for layer in act.layers:
        for strip in layer.strips:
            for bag in strip.channelbags:
                for curve in bag.fcurves:
                    for point in curve.keyframe_points: point.interpolation = 'CONSTANT'


domain = body('box', (wide / 2, wide / 2, high / 2), (0, 0, high / 2), 'domain'); m = domain.modifiers.new('f', 'FLUID'); m.fluid_type = 'DOMAIN'; d = m.domain_settings
d.domain_type = 'GAS'; d.resolution_max = a.res; d.cache_directory = cache; d.cache_type = 'ALL'; d.cache_frame_start, d.cache_frame_end = 1, K['end']; d.cache_data_format = 'OPENVDB'
d.use_adaptive_domain = False; d.use_noise = True; d.noise_scale = 2; d.noise_strength = 1.6; d.time_scale = 1.0
for side in ('front', 'back', 'left', 'right', 'top'): setattr(d, f'use_collision_border_{side}', False)
d.use_collision_border_bottom = True


def source(kind, size, at, name, density, fuel, heat, until, velocity=(0, 0, 0), start=1, normal=0.):
    o = body(kind, size, at, name); m = o.modifiers.new('f', 'FLUID'); m.fluid_type = 'FLOW'; f = m.flow_settings
    f.flow_behavior = 'INFLOW'; f.flow_type = 'BOTH' if fuel else 'SMOKE'; f.density = density; f.fuel_amount = fuel; f.temperature = heat; f.flow_source = 'MESH'; f.volume_density = 1.; f.surface_distance = .5
    if any(velocity) or normal: f.use_initial_velocity = True; f.velocity_factor = 0; f.velocity_coord = velocity; f.velocity_normal = normal
    keys(f, 'use_inflow', [(0, start <= 0), (start, True), (until, False)] if start > 0 else [(0, True), (until, False)]); return o


if a.what == 'blast':
    d.alpha = .2; d.beta = 2.4; d.vorticity = .4; d.burning_rate = .8; d.flame_smoke = 1.1; d.flame_vorticity = .9; d.flame_ignition = 1.2; d.flame_max_temp = 2.6; d.use_dissolve_smoke = True; d.dissolve_speed = 60; d.use_dissolve_smoke_log = True
    source('ball', (.42, .42, .34), (0, 0, .40), 'core', .6, 1.5, 2.2, 5, normal=6.)
    for i in range(7):
        t = i * 2 * math.pi / 7 + rnd.random() * .7; q = .30 + .16 * rnd.random(); up = 3.5 + 4.5 * rnd.random()
        source('ball', (.17, .17, .17), (math.cos(t) * q, math.sin(t) * q, .35 + .25 * rnd.random()), f'arm{i}', .5, 1.4, 2.0, 4 + i % 3, velocity=(math.cos(t) * 7.5, math.sin(t) * 7.5, up), start=1 + i % 2)
elif a.what == 'dirt':
    d.alpha = .9; d.beta = .3; d.vorticity = .25; d.use_dissolve_smoke = True; d.dissolve_speed = 46; d.use_dissolve_smoke_log = True
    source('ball', (.34, .34, .16), (0, 0, .16), 'core', 1.6, 0, .4, 5, velocity=(0, 0, 5.5))
    for i in range(9):
        t = i * 2 * math.pi / 9 + rnd.random() * .5; lean = 1.2 + 1.6 * rnd.random()
        source('ball', (.12, .12, .10), (math.cos(t) * .26, math.sin(t) * .26, .14), f'arm{i}', 1.5, 0, .2, 4 + i % 3, velocity=(math.cos(t) * lean, math.sin(t) * lean, 4.2 + 3.4 * rnd.random()))
elif a.what == 'flame':
    d.alpha = .3; d.beta = 1.7; d.vorticity = .3; d.burning_rate = .75; d.flame_smoke = .55; d.flame_vorticity = .7; d.flame_ignition = 1.3; d.flame_max_temp = 2.2; d.use_dissolve_smoke = True; d.dissolve_speed = 40; d.use_dissolve_smoke_log = True
    for i in range(5):
        t = i * 2 * math.pi / 5; source('ball', (.20, .20, .10), (math.cos(t) * .26, math.sin(t) * .26, .10), f'bed{i}', .15, .75, 1.3, 400, start=0)
else:
    d.alpha = .1; d.beta = .75; d.vorticity = .3; d.use_dissolve_smoke = True; d.dissolve_speed = 55; d.use_dissolve_smoke_log = True
    source('ball', (.36, .36, .30), (0, 0, .42), 'core', 1.2, 0, 1.1, 7, velocity=(0, 0, 1.2), normal=.9)

sc.frame_set(1); bpy.context.view_layer.objects.active = domain; domain.select_set(True)
with bpy.context.temp_override(object=domain, active_object=domain, selected_objects=[domain]): print('BAKE', bpy.ops.fluid.bake_all())

mat = bpy.data.materials.new('gas'); mat.use_nodes = True; t = mat.node_tree; t.nodes.clear(); out = t.nodes.new('ShaderNodeOutputMaterial'); v = t.nodes.new('ShaderNodeVolumePrincipled'); t.links.new(v.outputs[0], out.inputs['Volume'])
info = lambda name: (lambda n: (setattr(n, 'attribute_name', name), n)[1])(t.nodes.new('ShaderNodeAttribute')); thick = t.nodes.new('ShaderNodeMath'); thick.operation = 'MULTIPLY'; t.links.new(info('density').outputs['Fac'], thick.inputs[0]); thick.inputs[1].default_value = {'blast': 7., 'dirt': 9., 'flame': 3.5, 'puff': 6.}[a.what]
v.inputs['Density Attribute'].default_value = ''; v.inputs['Temperature Attribute'].default_value = ''; v.inputs['Color'].default_value = (.92, .92, .92, 1); v.inputs['Anisotropy'].default_value = .1; t.links.new(thick.outputs[0], v.inputs['Density'])
hot = t.nodes.new('ShaderNodeMath'); hot.operation = 'POWER'; t.links.new(info('flame').outputs['Fac'], hot.inputs[0]); hot.inputs[1].default_value = 1.7
burn = t.nodes.new('ShaderNodeMath'); burn.operation = 'MULTIPLY'; t.links.new(hot.outputs[0], burn.inputs[0]); burn.inputs[1].default_value = 0.; v.inputs['Emission Color'].default_value = (1, 1, 1, 1); t.links.new(burn.outputs[0], v.inputs['Emission Strength'])
domain.data.materials.append(mat)

sun = bpy.data.lights.new('sun', 'SUN'); sun.angle = .05; s = bpy.data.objects.new('sun', sun); bpy.context.collection.objects.link(s); s.rotation_euler = Vector((.62, .34, -.72)).to_track_quat('-Z', 'Y').to_euler()
# The sky lights the smoke, the camera sees a plain wall behind it.
world = bpy.data.worlds.new('w'); sc.world = world; world.use_nodes = True; n = world.node_tree; sky = n.nodes['Background']; wall = n.nodes.new('ShaderNodeBackground'); wall.inputs[0].default_value = (1, 1, 1, 1)
either = n.nodes.new('ShaderNodeMixShader'); n.links.new(n.nodes.new('ShaderNodeLightPath').outputs['Is Camera Ray'], either.inputs[0]); n.links.new(sky.outputs[0], either.inputs[1]); n.links.new(wall.outputs[0], either.inputs[2]); n.links.new(either.outputs[0], n.nodes['World Output'].inputs[0])
tilt = math.radians(52); cam = bpy.data.cameras.new('c'); cam.type = 'ORTHO'; cam.ortho_scale = K['view']; e = bpy.data.objects.new('c', cam); bpy.context.collection.objects.link(e); sc.camera = e
way = Vector((0, -math.cos(tilt), math.sin(tilt))); e.location = Vector((0, 0, K['middle'])) + way * 20; e.rotation_euler = way.to_track_quat('Z', 'Y').to_euler()
sc.render.engine = 'CYCLES'; sc.cycles.device = 'CPU'; sc.cycles.samples = a.samples; sc.cycles.use_denoising = True; sc.cycles.volume_max_steps = 256; sc.cycles.volume_bounces = 3; sc.cycles.max_bounces = 6
sc.render.resolution_x = sc.render.resolution_y = a.px; sc.view_settings.view_transform = 'Raw'; sc.render.image_settings.file_format = 'OPEN_EXR'; sc.render.image_settings.color_mode = 'RGBA'; sc.render.image_settings.color_depth = '16'


def shoot(sun_light, sky_light, behind, glow, grey):
    sun.energy = sun_light; sky.inputs[1].default_value = sky_light; wall.inputs[1].default_value = behind; burn.inputs[1].default_value = glow; v.inputs['Color'].default_value = (grey, grey, grey, 1)
    path = sc.render.filepath = f'{a.dir}/{a.what}.exr'; bpy.ops.render.render(write_still=True); im = bpy.data.images.load(path); px = np.empty(a.px * a.px * 4, np.float32); im.pixels.foreach_get(px); bpy.data.images.remove(im); os.remove(path)
    return px.reshape(a.px, a.px, 4)[::-1, :, 0]


frames = [int(f) for f in a.frames.split(',')] if a.frames else K['take']; rows = []
for f in frames:
    sc.frame_set(f); burns = a.what in ('blast', 'flame')
    rows.append(np.dstack([shoot(3.6, .30, 0, 0, .92), shoot(0, 0, 0, 5, 0) if burns else np.zeros((a.px, a.px)), 1 - shoot(0, 0, 1, 0, 0)]))
np.savez_compressed(f'{a.dir}/{a.what}.npz', frames=np.array(rows, np.float32), numbers=frames); shutil.rmtree(cache, ignore_errors=True)
print('DONE', a.what, len(rows), 'light', float(np.array(rows)[..., 0].max()), 'heat', float(np.array(rows)[..., 1].max()))

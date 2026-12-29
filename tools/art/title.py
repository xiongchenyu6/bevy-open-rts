"""The picture behind the menus: blender -b -P title.py -- <built models> <repo> <fire films> <sky.hdr> <out.png> [--size 1920] [--samples 160]

A battle of the three factions, put together from the models, the ground and the fire of the game.
The left third stays calm: the menu lies on it. The sky is a photograph (see ASSETS.md)."""
import argparse
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import numpy as np
from mathutils import Vector

from stage import figure, light, linear

arguments = argparse.ArgumentParser()
for name in ("kit", "repo", "fire", "sky", "out"):
    arguments.add_argument(name)
arguments.add_argument("--size", type=int, default=1920)
arguments.add_argument("--samples", type=int, default=160)
arguments = arguments.parse_args(sys.argv[sys.argv.index("--") + 1:])
chance = np.random.default_rng(4)

BLUE, RED, VIOLET = "#2f6fc4", "#b8321c", "#8a2fb8"
TANK = (2.05, 5.5, 0)
# Model, team, place (right, away, up), the way it looks, turret.
CAST = [
    ("al_tank", BLUE, TANK, (-0.80, -0.60), 14),
    ("de_walker", RED, (-0.75, 8.8, 0), (0.42, -0.90), 6),
    ("de_tank", RED, (-4.3, 11.5, 0), (0.75, -0.66), -12),
    ("de_hammer", RED, (-1.9, 16.5, 0), (0.6, -0.8), 0),
    ("de_buggy", RED, (-6.6, 8.3, 0), (0.95, -0.3), 0),
    ("al_railgun", BLUE, (6.4, 9.6, 0), (-0.95, -0.3), 8),
    ("al_scout", BLUE, (3.6, 12.0, 0), (-0.98, 0.2), 20),
    ("al_artillery", BLUE, (9.6, 17.0, 0), (-1, 0.1), 0),
    ("al_heli", BLUE, (4.4, 12.5, 4.4), (-0.92, -0.35), 0),
    ("ch_gunship", VIOLET, (-1.0, 19.0, 6.6), (0.5, -0.85), 0),
    ("ch_drone", VIOLET, (-3.3, 15.0, 5.2), (0.6, -0.8), 0),
    ("ch_drone", VIOLET, (0.6, 24.0, 7.9), (0.55, -0.8), 0),
    ("al_hq", BLUE, (17.0, 33.0, 0), (-0.8, -0.6), 0),
    ("al_radar", BLUE, (10.5, 36.0, 0), (-0.8, -0.6), 30),
    ("de_furnace", RED, (-15.0, 38.0, 0), (0.6, -0.8), 0),
    ("de_factory", RED, (-9.5, 42.0, 0), (0.4, -0.9), 0),
    ("de_power", RED, (-20.0, 46.0, 0), (0.4, -0.9), 0),
]
# Film, picture, place of its middle, width in metres, brightness of the fire.
FIRES = [
    ("blast", 9, (1.6, 15.0, 1.7), 6.4, 3.4),
    ("blast", 15, (-7.0, 22.0, 3.0), 9.0, 2.6),
    ("flame", 5, (11.6, 21.0, 1.2), 3.6, 2.6),
    # A burning wreck out of sight.
    *(("puff", 4 + i, (11.6 - 0.035 * i ** 2.1, 21.0 + 0.1 * i, 1.7 + 0.75 * i + 0.05 * i * i), 3.6 + 0.62 * i, 0) for i in range(11)),
    ("dirt", 6, (-0.1, 7.2, 0.7), 2.2, 0),
    ("dirt", 9, (3.4, 6.9, 0.55), 2.0, 0),
]


def material(name):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    return mat, mat.node_tree.nodes, mat.node_tree.links


def node(nodes, kind, **values):
    new = nodes.new(kind)
    for key, value in values.items():
        setattr(new, key, value)
    return new


def picture(nodes, path, is_colour, projection=None):
    image = node(nodes, "ShaderNodeTexImage", image=bpy.data.images.load(path, check_existing=True))
    image.image.colorspace_settings.name = "sRGB" if is_colour else "Non-Color"
    return image


def ground():
    """A plain with low waves, ruts of tracks and the sand and the cracked earth of the desert."""
    side = 700
    steps = np.linspace(-1, 1, side)
    across = np.sign(steps) * np.abs(steps) ** 2.2 * 90
    away = np.linspace(0, 1, side) ** 2.4 * 170 - 3
    x, y = np.meshgrid(across, away)
    z = 0.05 * np.sin(x * 0.9 + 1.3 * np.sin(y * 0.4)) + 0.04 * np.sin(y * 1.7 + x * 0.6)
    z += 0.5 * np.clip((y - 24) / 60, 0, 1) * np.sin(x * 0.11 + 2) * np.sin(y * 0.09)
    # Where the tank in front has driven.
    for lane in (-0.72, 0.72):
        along = (x - TANK[0]) * 0.80 + (y - TANK[1]) * 0.60
        beside = (x - TANK[0]) * -0.60 + (y - TANK[1]) * 0.80 - lane
        rut = np.exp(-(beside / 0.2) ** 4) * (along > -1.2) * np.clip((14 - along) / 6, 0, 1)
        z -= rut * (0.05 + 0.022 * np.sign(np.sin(along * 26)))
    places = np.stack([x, y, z], -1).reshape(-1, 3)
    index = np.arange(side * side).reshape(side, side)
    faces = np.stack([index[:-1, :-1], index[:-1, 1:], index[1:, 1:], index[1:, :-1]], -1).reshape(-1, 4)
    mesh = bpy.data.meshes.new("ground")
    mesh.from_pydata(places.tolist(), [], faces.tolist())
    mesh.polygons.foreach_set("use_smooth", [True] * len(faces))
    body = bpy.data.objects.new("ground", mesh)
    bpy.context.collection.objects.link(body)

    mat, nodes, links = material("ground")
    shine = nodes["Principled BSDF"]
    where = node(nodes, "ShaderNodeTexCoord")
    noise = node(nodes, "ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value, noise.inputs["Detail"].default_value = 0.16, 6
    links.new(where.outputs["Object"], noise.inputs["Vector"])
    edge = node(nodes, "ShaderNodeMapRange")
    edge.inputs[1].default_value, edge.inputs[2].default_value = 0.47, 0.56
    links.new(noise.outputs[0], edge.inputs[0])
    folder = f"{arguments.repo}/assets/terrain/desert"
    shown = []
    for layer, size in ((0, 2.6), (2, 3.4)):
        scale = node(nodes, "ShaderNodeVectorMath", operation="SCALE")
        scale.inputs[3].default_value = 1 / size
        links.new(where.outputs["Object"], scale.inputs[0])
        colour = picture(nodes, f"{folder}/{layer}_colour.jpg", True)
        relief = picture(nodes, f"{folder}/{layer}_relief.jpg", False)
        for image in (colour, relief):
            links.new(scale.outputs[0], image.inputs[0])
        shown.append((colour, relief))

    def mix(pick):
        both = node(nodes, "ShaderNodeMix", data_type="RGBA")
        links.new(edge.outputs[0], both.inputs[0])
        links.new(shown[0][pick].outputs[0], both.inputs[6])
        links.new(shown[1][pick].outputs[0], both.inputs[7])
        return both.outputs[2]

    darker = node(nodes, "ShaderNodeMix", data_type="RGBA", blend_type="MULTIPLY")
    darker.inputs[0].default_value = 1
    darker.inputs[7].default_value = (0.62, 0.55, 0.52, 1)
    links.new(mix(0), darker.inputs[6])
    links.new(darker.outputs[2], shine.inputs["Base Color"])
    height = node(nodes, "ShaderNodeSeparateColor")
    links.new(mix(1), height.inputs[0])
    bump = node(nodes, "ShaderNodeBump")
    bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.9, 0.05
    links.new(height.outputs[2], bump.inputs["Height"])
    links.new(bump.outputs[0], shine.inputs["Normal"])
    shine.inputs["Roughness"].default_value = 0.9
    mesh.materials.append(mat)


def stones():
    """Boulders and rubble, and mesas far away."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=f"{arguments.repo}/assets/terrain/rocks.glb")
    kinds = [o for o in bpy.data.objects if o not in before and o.type == "MESH"]
    mat, nodes, links = material("stone")
    where = node(nodes, "ShaderNodeTexCoord")
    grain = node(nodes, "ShaderNodeTexNoise")
    grain.inputs["Scale"].default_value, grain.inputs["Detail"].default_value = 3, 10
    links.new(where.outputs["Object"], grain.inputs["Vector"])
    ramp = node(nodes, "ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (*linear("#4a352a"), 1)
    ramp.color_ramp.elements[1].color = (*linear("#96735a"), 1)
    links.new(grain.outputs[0], ramp.inputs[0])
    links.new(ramp.outputs[0], nodes["Principled BSDF"].inputs["Base Color"])
    nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.92
    bump = node(nodes, "ShaderNodeBump")
    bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.6, 0.06
    links.new(grain.outputs[0], bump.inputs["Height"])
    links.new(bump.outputs[0], nodes["Principled BSDF"].inputs["Normal"])

    def put(place, size, tall=1.0):
        stone = kinds[chance.integers(len(kinds))].copy()
        bpy.context.collection.objects.link(stone)
        stone.data = stone.data.copy()
        stone.data.materials.clear()
        stone.data.materials.append(mat)
        stone.parent = None
        stone.rotation_mode = "XYZ"
        stone.location = place
        stone.rotation_euler = (math.pi / 2 if IS_UPRIGHT else 0, 0, chance.random() * 6.28)
        stone.scale = (size, size, size * tall)

    for _ in range(260):
        away = 1.6 + chance.random() ** 2 * 26
        aside = (chance.random() * 2 - 1) * (1.2 + away * 0.8)
        if abs(aside - TANK[0]) < 1.9 and abs(away - TANK[1]) < 1.9:
            continue
        put((aside, away, -0.01), 0.03 + 0.13 * chance.random() ** 3)
    for place, size in (((4.3, 3.3, -0.05), 0.42), ((5.4, 5.4, -0.1), 0.7), ((-3.4, 4.6, -0.1), 0.62), ((-2.7, 5.4, -0.05), 0.33)):
        put(place, size)
    for i in range(11):
        angle = math.radians(-46 + i * 9.2 + chance.random() * 5)
        far = 105 + 45 * chance.random()
        put((math.sin(angle) * far, math.cos(angle) * far, -4), 9 + 9 * chance.random(), 1.3)
    for kind in kinds:
        bpy.data.objects.remove(kind)


IS_UPRIGHT = False


def fire(kind, number, place, width, heat, eye):
    """A picture of the fire films on a card that faces the camera."""
    frames = np.load(f"{arguments.fire}/{kind}.npz")["frames"].astype(np.float32)
    frame = frames[number][::-1]
    glow = np.clip(frame[..., 1] / max(np.percentile(frames[..., 1], 99.7), 1e-6), 0, 1.2)
    grey = np.clip(frame[..., 0] / np.percentile(frames[..., 0][frames[..., 2] > 0.5], 99.5), 0, 1)
    size = len(frame)
    down, right = np.mgrid[:size, :size] / (size - 1) * 2 - 1
    fade = np.clip((1 - np.maximum(abs(down), abs(right))) * 8, 0, 1)
    shade = np.array(linear("#e0b184" if kind == "dirt" else "#4b4440"), np.float32)
    colour = np.zeros((size, size, 4), np.float32)
    colour[..., :3] = grey[..., None] * shade * (1.3 if kind == "dirt" else 0.75)
    if heat:
        # Dull red at the edge, orange, and a white-yellow heart.
        heart = np.clip((glow - 0.45) / 0.55, 0, 1.3) ** 1.5
        colour[..., 0] += heat * (glow ** 1.6 + 1.6 * heart)
        colour[..., 1] += heat * (0.33 * glow ** 2.0 + 1.25 * heart)
        colour[..., 2] += heat * (0.02 * glow ** 3.0 + 0.38 * heart)
    hides = np.clip(frame[..., 2] * (0.75 if kind == "dirt" else 1.15), 0, 1)
    colour[..., 3] = np.maximum(hides, np.clip(glow * 1.3, 0, 1) if heat else 0) * fade
    image = bpy.data.images.new(f"{kind}{number}", size, size, alpha=True, float_buffer=True)
    image.colorspace_settings.name = "Non-Color"
    image.pixels.foreach_set(colour.reshape(-1))
    image.pack()
    mat, nodes, links = material(f"{kind}{number}")
    nodes.remove(nodes["Principled BSDF"])
    sheet = node(nodes, "ShaderNodeTexImage", image=image)
    image.alpha_mode = "CHANNEL_PACKED"
    shine, clear = node(nodes, "ShaderNodeEmission"), node(nodes, "ShaderNodeBsdfTransparent")
    both = node(nodes, "ShaderNodeMixShader")
    links.new(sheet.outputs[0], shine.inputs[0])
    links.new(sheet.outputs[1], both.inputs[0])
    links.new(clear.outputs[0], both.inputs[1])
    links.new(shine.outputs[0], both.inputs[2])
    links.new(both.outputs[0], nodes["Material Output"].inputs["Surface"])
    bpy.ops.mesh.primitive_plane_add(size=width, location=place)
    card = bpy.context.object
    card.data.materials.append(mat)
    card.visible_shadow = False
    look = Vector(eye) - Vector(place)
    card.rotation_euler = Vector((look.x, look.y, look.z * 0.3)).to_track_quat("Z", "Y").to_euler()
    if heat:
        lamp = bpy.data.lights.new("fire", "POINT")
        lamp.energy, lamp.color, lamp.shadow_soft_size = heat * width * 90, (1, 0.45, 0.14), width * 0.2
        thing = bpy.data.objects.new("fire", lamp)
        bpy.context.collection.objects.link(thing)
        thing.location = Vector(place) + look.normalized() * width * 0.2


def weather(mat):
    """Dust from below, streaks of dirt and paint that has come off at the edges."""
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    shine = nodes["Principled BSDF"]
    place, normal = node(nodes, "ShaderNodeNewGeometry"), node(nodes, "ShaderNodeBevel", samples=6)
    normal.inputs["Radius"].default_value = 0.022

    def math_node(operation, a, b=None, is_clamped=False):
        new = node(nodes, "ShaderNodeMath", operation=operation, use_clamp=is_clamped)
        for slot, value in enumerate((a, b)):
            if value is not None and hasattr(value, "links"):
                links.new(value, new.inputs[slot])
            elif value is not None:
                new.inputs[slot].default_value = value
        return new.outputs[0]

    def noise(scale, detail=5):
        stretched = node(nodes, "ShaderNodeVectorMath", operation="MULTIPLY")
        stretched.inputs[1].default_value = scale
        links.new(place.outputs["Position"], stretched.inputs[0])
        new = node(nodes, "ShaderNodeTexNoise")
        new.inputs["Scale"].default_value, new.inputs["Detail"].default_value = 1, detail
        links.new(stretched.outputs[0], new.inputs["Vector"])
        return new.outputs[0]

    def between(value, low, high):
        new = node(nodes, "ShaderNodeMapRange", interpolation_type="SMOOTHSTEP")
        new.inputs[1].default_value, new.inputs[2].default_value = low, high
        links.new(value, new.inputs[0])
        return new.outputs[0]

    def mix(share, a, b, blend="MIX"):
        new = node(nodes, "ShaderNodeMix", data_type="RGBA", blend_type=blend)
        links.new(share, new.inputs[0])
        links.new(a, new.inputs[6])
        new.inputs[7].default_value = (*b, 1)
        return new.outputs[2]

    parts, up = node(nodes, "ShaderNodeSeparateXYZ"), node(nodes, "ShaderNodeSeparateXYZ")
    links.new(place.outputs["Position"], parts.inputs[0])
    links.new(place.outputs["Normal"], up.inputs[0])
    bent = node(nodes, "ShaderNodeVectorMath", operation="DOT_PRODUCT")
    links.new(normal.outputs[0], bent.inputs[0])
    links.new(place.outputs["Normal"], bent.inputs[1])
    edge = between(math_node("SUBTRACT", 1.0, bent.outputs["Value"]), 0.004, 0.05)
    chips = math_node("MULTIPLY", edge, between(noise((14, 14, 14)), 0.47, 0.56))
    chips = math_node("MAXIMUM", chips, math_node("MULTIPLY", between(noise((9, 9, 9), 9), 0.66, 0.69), 0.7))
    streaks = between(noise((11, 11, 1.1)), 0.42, 0.72)
    low = between(math_node("MULTIPLY", parts.outputs[2], -1.0), -1.15, 0.05)
    lies = math_node("MULTIPLY", math_node("MAXIMUM", up.outputs[2], 0.0), 0.42)
    dust = math_node("MULTIPLY", math_node("ADD", low, lies), between(noise((3.1, 3.1, 3.1), 8), 0.25, 0.66), True)

    paint = shine.inputs["Base Color"].links[0].from_socket
    paint = mix(math_node("MULTIPLY", streaks, 0.55), paint, linear("#6d5f55"), "MULTIPLY")
    paint = mix(chips, paint, linear("#4b4742"))
    paint = mix(math_node("MULTIPLY", dust, 0.8), paint, linear("#8d6748"))
    links.new(paint, shine.inputs["Base Color"])
    rough = shine.inputs["Roughness"].links[0].from_socket
    links.new(math_node("ADD", rough, math_node("MULTIPLY", dust, 0.4), True), shine.inputs["Roughness"])


def sparks(middle, count, reach, up):
    mat, nodes, links = material("spark")
    nodes["Principled BSDF"].inputs["Emission Color"].default_value = (1, 0.22, 0.03, 1)
    nodes["Principled BSDF"].inputs["Emission Strength"].default_value = 5
    corners, faces = [], []
    for _ in range(count):
        way = chance.normal(size=3)
        way[2] = abs(way[2]) * up
        way /= np.linalg.norm(way)
        far = reach * chance.random() ** 0.6
        at = np.array(middle) + way * far - np.array((0, 0, 0.10 * far * far * chance.random()))
        long, thin = way * (0.03 + 0.10 * chance.random()), np.cross(way, (0, 1, 0)) * 0.005
        start = len(corners)
        corners += [at - thin, at + thin, at + long]
        faces.append((start, start + 1, start + 2))
    mesh = bpy.data.meshes.new("sparks")
    mesh.from_pydata([tuple(c) for c in corners], [], faces)
    mesh.materials.append(mat)
    bpy.context.collection.objects.link(bpy.data.objects.new("sparks", mesh))


def heaven(sun):
    """The evening sky, turned until its sun stands where the light comes from."""
    world = bpy.data.worlds.new("w")
    bpy.context.scene.world = world
    world.use_nodes = True
    nodes, links = world.node_tree.nodes, world.node_tree.links
    where, turn = node(nodes, "ShaderNodeTexCoord"), node(nodes, "ShaderNodeMapping")
    turn.inputs["Rotation"].default_value = (0, 0, math.atan2(*SUN_IN_SKY) - math.atan2(sun[1], sun[0]))
    sky = node(nodes, "ShaderNodeTexEnvironment", image=bpy.data.images.load(arguments.sky))
    links.new(where.outputs["Generated"], turn.inputs["Vector"])
    links.new(turn.outputs[0], sky.inputs[0])
    # The camera sees it deeper and more colourful than it shines.
    deep, rich = node(nodes, "ShaderNodeGamma"), node(nodes, "ShaderNodeHueSaturation")
    deep.inputs["Gamma"].default_value = 2.1
    rich.inputs["Saturation"].default_value = 1.25
    links.new(sky.outputs[0], deep.inputs[0])
    links.new(deep.outputs[0], rich.inputs["Color"])
    warm = node(nodes, "ShaderNodeMix", data_type="RGBA", blend_type="MULTIPLY")
    warm.inputs[0].default_value = 1
    warm.inputs[7].default_value = (1, 0.72, 0.50, 1)
    links.new(rich.outputs[0], warm.inputs[6])
    seen, plain = nodes["Background"], node(nodes, "ShaderNodeBackground")
    links.new(warm.outputs[2], seen.inputs[0])
    links.new(sky.outputs[0], plain.inputs[0])
    seen.inputs[1].default_value, plain.inputs[1].default_value = 0.34, 0.30
    ray, both = node(nodes, "ShaderNodeLightPath"), node(nodes, "ShaderNodeMixShader")
    links.new(ray.outputs["Is Camera Ray"], both.inputs[0])
    links.new(plain.outputs[0], both.inputs[1])
    links.new(seen.outputs[0], both.inputs[2])
    links.new(both.outputs[0], nodes["World Output"].inputs["Surface"])
    light("SUN", "sun", 8.0, (1, 0.60, 0.30), sun, 0.02)
    light("SUN", "front", 1.5, (0.62, 0.76, 1), (-0.75, -0.6, 0.45), 0.25)


# Where the sun stands in belfast_sunset_puresky, as sine and cosine of its direction.
SUN_IN_SKY = (math.sin(math.pi * (2 - 2 * 0.667)), math.cos(math.pi * (2 - 2 * 0.667)))


def haze():
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 90, 15))
    box = bpy.context.object
    box.scale = (260, 190, 32)
    mat, nodes, links = material("haze")
    nodes.remove(nodes["Principled BSDF"])
    air = node(nodes, "ShaderNodeVolumeScatter")
    air.inputs["Color"].default_value = (1, 0.74, 0.52, 1)
    air.inputs["Density"].default_value, air.inputs["Anisotropy"].default_value = 0.0032, 0.6
    links.new(air.outputs[0], nodes["Material Output"].inputs["Volume"])
    box.data.materials.append(mat)


bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
ground()
stones()
for name, team, place, (dx, dy), turret in CAST:
    body, _ = figure(arguments.kit, name, team, dict(gait=0.3, turret=turret, open=0.0, work=0.4))
    body.location = place
    body.rotation_euler = (0, 0, math.atan2(-dx, dy))
for mat in list(bpy.data.materials):
    if mat.name.split(".")[0] in {row[0] for row in CAST}:
        weather(mat)
eye = (0.0, 0.0, 0.92)
for row in FIRES:
    fire(*row, eye)
sparks((1.6, 14.8, 1.2), 220, 5.5, 1.2)
sparks((11.6, 21.0, 1.4), 90, 3.4, 2.4)
heaven((0.42, 0.88, 0.20))
haze()

lens = bpy.data.cameras.new("c")
lens.lens, lens.sensor_width = 29, 36
lens.dof.use_dof, lens.dof.focus_distance, lens.dof.aperture_fstop = True, 8.0, 6.3
camera = bpy.data.objects.new("c", lens)
bpy.context.collection.objects.link(camera)
camera.location = eye
camera.rotation_euler = Vector((0.0, -1, -0.10)).to_track_quat("Z", "Y").to_euler()
scene.camera = camera
render = scene.render
render.resolution_x, render.resolution_y = arguments.size, arguments.size * 9 // 16
render.engine = "CYCLES"
scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = "CPU", arguments.samples, True
scene.cycles.max_bounces, scene.cycles.volume_bounces, scene.cycles.transparent_max_bounces = 6, 1, 16
scene.view_settings.view_transform = "AgX"
scene.view_settings.look = "AgX - High Contrast"
scene.view_settings.exposure = 0.1
render.filepath = arguments.out
bpy.ops.render.render(write_still=True)

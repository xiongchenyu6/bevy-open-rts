"""Portraits of all models for the interface: blender -b -P cameos.py -- <built models> <repo> <out dir>

Writes one picture for each model that src/registry.rs names, and `cameos.txt`, the order in which
`src/ui/glyphs.rs` expects them. `montage` puts them on one sheet (see ASSETS.md)."""
import math
import os
import re
import sys
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import numpy as np
from mathutils import Vector

from stage import figure, light, linear

SIZE = 160
FINE = 2
# Team colour, backdrop below and above, light from behind.
LOOKS = {
    "al": ("#2f6fc4", "#26333d", "#0b1116", "#7fc4ff"),
    "de": ("#b8321c", "#3a2a22", "#140c08", "#ff8a4a"),
    "ch": ("#8a2fb8", "#2e2640", "#0f0b18", "#b48cff"),
    "ne": ("#b9a88a", "#38362f", "#12110d", "#ffe2b0"),
}
EXTRA = ["ne_ore_1", "ne_crystal_1"]


def backdrop(below, above):
    """A floor that runs into a wall of darker colour behind the model."""
    bpy.ops.mesh.primitive_plane_add(size=400)
    floor = bpy.context.object
    mat = bpy.data.materials.new("floor")
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    place = nodes.new("ShaderNodeTexCoord")
    way = nodes.new("ShaderNodeVectorMath")
    way.operation = "LENGTH"
    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (*linear(below), 1)
    ramp.color_ramp.elements[1].color = (*linear(above), 1)
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[1].position = 0.15, 0.75
    shrink = nodes.new("ShaderNodeMath")
    shrink.operation = "MULTIPLY"
    links.new(place.outputs["Object"], way.inputs[0])
    links.new(way.outputs["Value"], shrink.inputs[0])
    links.new(shrink.outputs[0], ramp.inputs[0])
    links.new(ramp.outputs[0], nodes["Principled BSDF"].inputs["Base Color"])
    nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.8
    floor.data.materials.append(mat)
    return shrink.inputs[1]


def shoot(folder, name, path, is_house=False, look=None, side=SIZE * FINE, fill=0.90):
    team, below, above, rim = look or LOOKS[name[:2]]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    is_soldier = "rest" in np.load(f"{folder}/{name}.npz")
    body, place = figure(folder, name, team, dict(gait=0.25, turret=-18, open=0.0, work=0.4))
    tilt = math.radians(33 if is_house else 16 if is_soldier else 29)
    body.rotation_euler.z = math.radians(208 if is_house else 216)
    if is_soldier:
        # From the belt upwards; launchers lie on the right shoulder and must not hide the head.
        body.rotation_euler.z = math.radians(138 if name.endswith("_rocket") else 216)
        place = place[place[:, 2] > 0.56 * place[:, 2].max()]
    bpy.context.view_layer.update()
    points = np.array(body.matrix_world.to_3x3()) @ place.T
    reach = float(np.linalg.norm(points[:2], axis=0).max())
    backdrop(below, above).default_value = 1 / (reach * 2.6)
    light("SUN", "key", 4.4, (1, 0.93, 0.82), (-0.55, -0.55, 0.85), 0.05)
    light("SUN", "rim", 3.2, linear(rim), (0.8, 0.9, 0.45), 0.08)
    world = bpy.data.worlds.new("w")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.6, 0.72, 1, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.55

    camera = bpy.data.cameras.new("c")
    camera.lens, camera.sensor_width = 70, 36
    eye = bpy.data.objects.new("c", camera)
    bpy.context.collection.objects.link(eye)
    scene.camera = eye
    look = Vector((0, -math.cos(tilt), math.sin(tilt)))
    eye.rotation_euler = look.to_track_quat("Z", "Y").to_euler()
    bpy.context.view_layer.update()
    # Back off until everything is in the picture, with the middle of the outline in its middle.
    right, up = np.array((1, 0, 0)), np.array((0, math.sin(tilt), math.cos(tilt)))
    back = np.array(look)
    middle = points.mean(axis=1)
    view = 18 / 70 * fill
    far = reach * 6
    for _ in range(12):
        depth = far - (points.T - middle) @ back
        x, y = ((points.T - middle) @ right) / depth, ((points.T - middle) @ up) / depth
        shift = right * (x.max() + x.min()) / 2 * far + up * (y.max() + y.min()) / 2 * far
        middle = middle + shift
        far *= max(x.max() - x.min(), y.max() - y.min()) / 2 / view
    eye.location = Vector(middle + back * far)

    render = scene.render
    render.resolution_x = render.resolution_y = side
    render.engine = "CYCLES"
    scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = "CPU", 24, True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = 0.35
    render.filepath = path
    bpy.ops.render.render(write_still=True)


def names(repo):
    text = (Path(repo) / "src/registry.rs").read_text()
    rows = re.findall(r'row\(\s*"(\w+)",\s*(?:Some\(\w+\)|None),\s*"(\w+)"', text)
    return sorted({model for _, model in rows} | set(EXTRA)), rows


def main():
    folder, repo, out = sys.argv[sys.argv.index("--") + 1:][:3]
    only = sys.argv[sys.argv.index("--") + 4:]
    order, rows = names(repo)
    buildings = re.findall(r'building\(\s*"(\w+)"', (Path(repo) / "src/registry.rs").read_text())
    houses = {model for thing, model in rows if thing in buildings}
    os.makedirs(out, exist_ok=True)
    Path(out, "cameos.txt").write_text("\n".join(order) + "\n")
    for name in order:
        if only and name not in only:
            continue
        if not os.path.exists(f"{folder}/{name}.npz"):
            print("no model yet:", name)
            continue
        shoot(folder, name, f"{out}/{name}.png", name in houses)


if __name__ == "__main__":
    main()

"""The built models of the game in Blender, for pictures of them. Used by cameos.py and scenes.py."""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import numpy as np
from mathutils import Vector

import motion


def linear(text):
    parts = [int(text[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return tuple(p / 12.92 if p <= 0.04045 else ((p + 0.055) / 1.055) ** 2.4 for p in parts)


def paint(folder, name, team):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    body = nodes["Principled BSDF"]

    def sheet(kind, is_colour):
        image = nodes.new("ShaderNodeTexImage")
        image.image = bpy.data.images.load(f"{folder}/{name}_{kind}.png")
        image.image.colorspace_settings.name = "sRGB" if is_colour else "Non-Color"
        parts = nodes.new("ShaderNodeSeparateColor")
        links.new(image.outputs[0], parts.inputs[0])
        return image, parts

    def multiply(share, a, b):
        mix = nodes.new("ShaderNodeMix")
        mix.data_type, mix.blend_type = "RGBA", "MULTIPLY"
        links.new(share, mix.inputs[0]) if hasattr(share, "links") else setattr(mix.inputs[0], "default_value", share)
        links.new(a, mix.inputs[6])
        links.new(b, mix.inputs[7]) if hasattr(b, "links") else setattr(mix.inputs[7], "default_value", b)
        return mix.outputs[2]

    colour, _ = sheet("colour", True)
    _, surface = sheet("surface", False)
    _, mask = sheet("mask", False)
    shown = multiply(mask.outputs[0], colour.outputs[0], (*linear(team), 1))
    shown = multiply(0.55, shown, surface.outputs[2])
    links.new(shown, body.inputs["Base Color"])
    links.new(surface.outputs[0], body.inputs["Roughness"])
    links.new(surface.outputs[1], body.inputs["Metallic"])
    links.new(colour.outputs[0], body.inputs["Emission Color"])
    glow = nodes.new("ShaderNodeMath")
    glow.operation = "MULTIPLY"
    glow.inputs[1].default_value = 4
    links.new(mask.outputs[1], glow.inputs[0])
    links.new(glow.outputs[0], body.inputs["Emission Strength"])
    return mat


def figure(folder, name, team, pose):
    """A built model with its moving parts in this pose. Its front is at +y."""
    data = np.load(f"{folder}/{name}.npz")
    place, normal = motion.apply(
        json.loads(str(data["parts"])), data["position"], data["normal"], data["part"], data["side"], pose)
    mesh = bpy.data.meshes.new(name)
    count = len(place) // 3
    mesh.from_pydata(place.tolist(), [], np.arange(len(place)).reshape(-1, 3).tolist())
    mesh.uv_layers.new().data.foreach_set("uv", data["uv"].reshape(-1))
    mesh.polygons.foreach_set("use_smooth", [True] * count)
    mesh.normals_split_custom_set(normal.tolist())
    mesh.materials.append(paint(folder, name, team))
    body = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(body)
    return body, place


def light(kind, name, energy, colour, direction, angle):
    lamp = bpy.data.lights.new(name, kind)
    lamp.energy, lamp.color, lamp.angle = energy, colour, angle
    thing = bpy.data.objects.new(name, lamp)
    bpy.context.collection.objects.link(thing)
    thing.rotation_euler = Vector(direction).to_track_quat("Z", "Y").to_euler()

"""The picture behind the menus and the pictures of the missions, from the models, the ground, the rocks, the plants and the fire of the game.

blender -b -P scenes.py -- <scene> <built models> <repo> <fire films> <folder of skies> <out.png> [--size 1920] [--samples 160]

A scene is an entry of SCENES. Its skies are photographs (see ASSETS.md). x is right, y away from the camera, z up, in metres."""
import argparse
import math
import os
import sys
from types import SimpleNamespace

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import numpy as np
from mathutils import Quaternion, Vector

from stage import figure, light, linear

BLUE, RED, VIOLET, NOBODY = "#2f6fc4", "#b8321c", "#8a2fb8", "#b9a88a"
TEAL, WHITE_BLUE, TRACER = (0.10, 1.0, 0.82), (0.35, 0.72, 1.0), (1.0, 0.45, 0.12)

# Two ground pictures and the metres they cover, what dims them, dust on the machines, dirt in the air, colours of the stone, what lies on it.
DESERT = SimpleNamespace(folder="desert", layers=((0, 2.6), (2, 3.4)), dim=(0.62, 0.55, 0.52), dust="#8d6748", dirt="#e0b184",
                         stone=("#4a352a", "#96735a"), wall="desert/4_colour.jpg", cover=None)
SNOW = SimpleNamespace(folder="snow", layers=((0, 3.0), (3, 3.2)), dim=(0.74, 0.80, 0.90), dust="#b9c3cf", dirt="#dfe8f2",
                       stone=("#3a3f46", "#767c84"), wall="highland/4_colour.jpg", cover="#dbe5f0")
MEADOW = SimpleNamespace(folder="highland", layers=((0, 2.0), (2, 2.8)), dim=(0.80, 0.80, 0.66), dust="#5d4d38", dirt="#8d7a5c",
                         stone=("#45433b", "#8b8877"), wall="highland/4_colour.jpg", cover="#53652f")


def scene_of(land, sky, sun, cast, **more):
    """A scene with what most scenes have in common."""
    usual = dict(
        eye=(0.0, 0.0, 0.92), look=(0.0, 1, 0.10), lens=29, focus=8.0, exposure=0.1,
        sunlight=(8.0, (1, 0.60, 0.30), 0.02), front=(1.5, (0.62, 0.76, 1), (-0.75, -0.6, 0.45)),
        # How the camera sees the sky: gamma, saturation, tint, strength; and how strongly it shines.
        seen=(2.1, 1.25, (1, 0.72, 0.50), 0.34), shines=0.30,
        air=((1, 0.74, 0.52), 0.0032),
        # How much smoke is torn about.
        torn=0.55,
        fires=[], sparks=[], spray=[], beams=[], roads=[], ruts=[], river=None, boulders=[], walls=[], mesas=11, plants=[], scatter=[], snowfall=0, seed=4)
    return SimpleNamespace(land=land, sky=sky, sun=sun, cast=cast, **{**usual, **more})


def trail(start, end, count, width, grows):
    """The white smoke behind a rocket, for `fires`."""
    a, b = np.array(start, float), np.array(end, float)
    return [("steam", 3 + i * 9 // count, tuple(a + (b - a) * i / (count - 1)), width + grows * (1 - i / count), 0) for i in range(count)]


def shots(start, end, count=3):
    """Tracers on their way, for `beams`."""
    a, b = np.array(start, float), np.array(end, float)
    long = 1.1 / np.linalg.norm(b - a)
    return [(tuple(a + (b - a) * part), tuple(a + (b - a) * (part + long)), TRACER, 0.055, 4) for part in np.linspace(0.12, 0.92 - long, count)]


def column(foot, lean, count, width):
    """Smoke that rises from something out of sight or burning."""
    x, y, z = foot
    return [("puff", 4 + int(i), (x - lean * i ** 2.1, y + 0.1 * i, z + 0.75 * i + 0.05 * i * i), width + 0.62 * i, 0) for i in np.arange(count) * 11 / count]


# cast: model, team, place, the way it looks, pose. fires: film, picture, middle, width in metres, brightness of the fire.
# beams: from, to, colour, width, strength. walls: from, to, height; they look to the right of this way.
SCENES = {
    # A battle of the three factions. The left third stays calm: the menu lies on it.
    "title": scene_of(
        DESERT, "belfast_sunset_puresky_4k", (0.42, 0.88, 0.20),
        [
            ("al_tank", BLUE, (2.05, 5.5, 0), (-0.80, -0.60), dict(turret=14)),
            ("de_walker", RED, (-0.75, 8.8, 0), (0.42, -0.90), dict(turret=6)),
            ("de_tank", RED, (-4.3, 11.5, 0), (0.75, -0.66), dict(turret=-12)),
            ("de_hammer", RED, (-1.9, 16.5, 0), (0.6, -0.8), {}),
            ("de_buggy", RED, (-6.6, 8.3, 0), (0.95, -0.3), {}),
            ("al_railgun", BLUE, (6.4, 9.6, 0), (-0.95, -0.3), dict(turret=8)),
            ("al_scout", BLUE, (3.6, 12.0, 0), (-0.98, 0.2), dict(turret=20)),
            ("al_artillery", BLUE, (9.6, 17.0, 0), (-1, 0.1), {}),
            ("al_heli", BLUE, (4.4, 12.5, 4.4), (-0.92, -0.35), {}),
            ("ch_gunship", VIOLET, (-1.0, 19.0, 6.6), (0.5, -0.85), {}),
            ("ch_drone", VIOLET, (-3.3, 15.0, 5.2), (0.6, -0.8), {}),
            ("ch_drone", VIOLET, (0.6, 24.0, 7.9), (0.55, -0.8), {}),
            ("al_hq", BLUE, (17.0, 33.0, 0), (-0.8, -0.6), {}),
            ("al_radar", BLUE, (10.5, 36.0, 0), (-0.8, -0.6), dict(turret=30)),
            ("de_furnace", RED, (-15.0, 38.0, 0), (0.6, -0.8), {}),
            ("de_factory", RED, (-9.5, 42.0, 0), (0.4, -0.9), {}),
            ("de_power", RED, (-20.0, 46.0, 0), (0.4, -0.9), {}),
        ],
        fires=[
            ("blast", 9, (1.6, 15.0, 1.7), 6.4, 3.4),
            ("blast", 15, (-7.0, 22.0, 3.0), 9.0, 2.6),
            ("flame", 5, (11.6, 21.0, 1.2), 3.6, 2.6),
            *column((11.6, 21.0, 1.7), 0.035, 11, 3.6),
            ("dirt", 6, (-0.1, 7.2, 0.7), 2.2, 0),
            ("dirt", 9, (3.4, 6.9, 0.55), 2.0, 0),
        ],
        sparks=[((1.6, 14.8, 1.2), 220, 5.5, 1.2), ((11.6, 21.0, 1.4), 90, 3.4, 2.4)],
        ruts=[((2.05, 5.5), (0.80, 0.60))], torn=0,
        boulders=[((4.3, 3.3, -0.05), 0.42), ((5.4, 5.4, -0.1), 0.7), ((-3.4, 4.6, -0.1), 0.62), ((-2.7, 5.4, -0.05), 0.33)],
    ),
    # Hold the Line: the canyon from behind the own guns.
    "mission_01": scene_of(
        DESERT, "sunflowers_puresky", (-0.62, -0.10, 0.62),
        [
            ("al_turret", BLUE, (-2.75, 5.9, 0), (0.34, 1), {}),
            ("al_rifle", BLUE, (-1.15, 5.0, 0), (0.12, 1), {}),
            ("al_rifle", BLUE, (-0.45, 6.5, 0), (0.06, 1), {}),
            ("al_rocket", BLUE, (2.05, 4.9, 0), (-0.16, 1), {}),
            ("al_rifle", BLUE, (1.35, 6.9, 0), (-0.08, 1), {}),
            ("al_tank", BLUE, (4.5, 8.4, 0), (-0.42, 1), dict(turret=6, gun=2)),
            ("de_buggy", RED, (-1.7, 13.4, 0), (0.22, -1), {}),
            ("de_buggy", RED, (0.8, 15.2, 0), (-0.05, -1), {}),
            ("de_tank", RED, (-3.0, 17.6, 0), (0.16, -1), dict(turret=-4)),
            ("de_tank", RED, (2.6, 19.4, 0), (-0.18, -1), dict(turret=5)),
            ("de_walker", RED, (-0.4, 20.6, 0), (0.05, -1), {}),
            ("de_hammer", RED, (-2.2, 28.0, 0), (0.05, -1), {}),
            ("de_tank", RED, (1.6, 32.0, 0), (0, -1), {}),
        ],
        eye=(0.2, 0.0, 1.75), look=(-0.02, 1, 0.02), lens=27, focus=9.0, exposure=0.1,
        sunlight=(5.2, (1, 0.90, 0.76), 0.012), front=(0.5, (0.62, 0.76, 1), (0.6, -0.7, 0.4)),
        seen=(1.25, 1.35, (0.72, 0.92, 1.12), 0.62), shines=0.55, air=((0.92, 0.88, 0.80), 0.0016),
        fires=[
            ("blast", 3, (3.35, 10.9, 1.05), 1.3, 4.0),
            ("blast", 8, (4.6, 15.6, 1.2), 3.4, 3.2),
            ("dirt", 7, (-2.3, 15.6, 0.7), 2.4, 0), ("dirt", 8, (1.2, 17.4, 0.7), 2.4, 0),
            ("dirt", 9, (-3.4, 21.0, 1.2), 4.4, 0), ("dirt", 6, (2.9, 23.0, 1.2), 4.4, 0), ("dirt", 8, (-0.5, 27.0, 1.6), 6.0, 0), ("dirt", 9, (0.5, 38.0, 3.0), 12.0, 0),
            ("flame", 4, (-5.3, 16.4, 0.9), 2.0, 2.4), *column((-5.3, 16.6, 1.4), -0.02, 30, 2.0),
        ],
        beams=[*shots((-2.2, 7.4, 1.15), (-1.7, 12.6, 0.7), 2), *shots((-1.05, 5.8, 0.86), (0.6, 14.6, 0.6)), *shots((1.3, 7.6, 0.86), (0.9, 14.6, 0.6), 2)],
        sparks=[((4.6, 15.4, 0.9), 90, 2.6, 1.2)],
        walls=[((-8.6, 8.0), (-6.6, 76.0), 9.5), ((8.2, 78.0), (10.4, 11.0), 10.5)],
        boulders=[((-4.9, 8.4, -0.1), 0.8), ((-5.9, 12.6, -0.1), 1.3), ((7.6, 13.6, -0.1), 1.2), ((6.9, 18.5, -0.1), 0.9), ((-5.9, 25.0, -0.1), 1.4), ((3.5, 3.9, -0.05), 0.3)],
        scatter=[(("shrub_dry",), 9, (9, 34), 0.8), (("grass_dry", "twigs"), 34, (5.5, 20), 0.9)], mesas=0,
    ),
    # Strike the Outpost: into the base of Chaos at dusk.
    "mission_02": scene_of(
        DESERT, "qwantani_dusk_2_puresky", (0.55, 0.80, 0.16),
        [
            ("al_tank", BLUE, (-2.55, 5.9, 0), (0.55, 0.84), dict(turret=-10)),
            ("al_tank", BLUE, (4.1, 9.6, 0), (-0.22, 1), dict(turret=4)),
            ("al_scout", BLUE, (-5.6, 11.5, 0), (0.62, 0.78), dict(turret=-10)),
            ("al_heli", BLUE, (-4.6, 14.0, 5.0), (0.62, 0.78), {}),
            ("ch_hq", VIOLET, (1.7, 20.5, 0), (-0.12, -1), {}),
            ("ch_turret", VIOLET, (-3.4, 16.4, 0), (0.1, -1), {}),
            ("ch_turret", VIOLET, (7.4, 16.2, 0), (-0.45, -1), {}),
            ("ch_power", VIOLET, (-8.4, 24.0, 0), (0.3, -1), {}),
            ("ch_coil", VIOLET, (-5.6, 20.0, 0), (0.2, -1), {}),
            ("ch_barracks", VIOLET, (10.5, 24.0, 0), (-0.5, -1), {}),
            ("ch_tank", VIOLET, (1.5, 12.6, 0), (-0.45, -0.90), {}),
            ("ch_rifle", VIOLET, (-0.6, 13.2, 0), (-0.15, -1), {}),
            ("ch_rifle", VIOLET, (-1.7, 14.0, 0), (-0.05, -1), {}),
        ],
        look=(0.0, 1, 0.15), exposure=0.35,
        sunlight=(3.4, (1, 0.50, 0.42), 0.03), front=(1.8, (0.55, 0.62, 1), (-0.6, -0.7, 0.5)),
        seen=(1.7, 1.3, (0.95, 0.72, 1), 0.5), shines=0.42, air=((0.86, 0.66, 1), 0.0020),
        fires=[
            ("blast", 3, (-0.85, 8.6, 1.12), 1.1, 4.0),
            ("blast", 9, (3.6, 17.0, 1.3), 3.8, 3.0),
            ("dirt", 7, (-3.9, 4.6, 0.5), 1.8, 0), ("dirt", 7, (-6.6, 10.2, 0.6), 2.4, 0),
            ("flame", 6, (8.6, 20.5, 1.2), 2.6, 2.6), *column((8.6, 20.7, 1.8), 0.03, 32, 2.6),
        ],
        beams=[((7.2, 15.6, 1.75), (-3.9, 13.7, 4.7), TEAL, 0.26, 8), ((1.1, 11.9, 1.0), (-1.3, 7.3, 1.05), TEAL, 0.22, 8)],
        sparks=[((-3.9, 13.6, 4.7), 40, 1.3, 0.4), ((-1.3, 7.3, 1.05), 26, 0.7, 1.0), ((3.6, 16.8, 1.0), 90, 3.2, 1.2)],
        ruts=[((-2.55, 5.9), (-0.55, -0.84))],
        boulders=[((-4.6, 4.4, -0.05), 0.5), ((4.2, 4.6, -0.1), 0.5), ((10.6, 14.0, -0.1), 1.4), ((-10.0, 17.0, -0.1), 1.7)],
        scatter=[(("shrub_dry",), 8, (9, 26), 0.8), (("grass_dry", "twigs"), 22, (5, 16), 0.9)],
    ),
    # Canyon Siege: the ore fields in the middle of the snowy valley.
    "mission_03": scene_of(
        SNOW, "overcast_soil_puresky", (-0.5, 0.45, 0.70),
        [
            ("al_rocket", BLUE, (-1.75, 4.5, 0), (0.42, 0.9), {}),
            ("al_rocket", BLUE, (-3.35, 6.5, 0), (0.50, 0.86), {}),
            ("al_rifle", BLUE, (-0.65, 6.6, 0), (0.70, 0.72), {}),
            ("al_tank", BLUE, (-4.5, 15.2, 0), (0.96, 0.10), dict(turret=2)),
            ("de_airship", RED, (2.9, 14.5, 5.3), (-0.74, -0.68), {}),
            ("de_drill", RED, (4.1, 10.2, 0), (-0.86, -0.50), {}),
            ("de_walker", RED, (8.2, 14.6, 0), (-0.7, -0.7), {}),
            ("de_tank", RED, (1.4, 17.5, 0), (-0.5, -0.86), dict(turret=-8)),
            ("ne_ore_1", NOBODY, (0.7, 9.0, 0), (0, 1), {}),
            ("ne_ore_3", NOBODY, (-0.9, 10.7, 0), (1, 0.4), {}),
            ("ne_crystal_2", NOBODY, (-2.0, 11.4, 0), (0.3, -1), {}),
        ],
        look=(0.0, 1, 0.17), exposure=0.25,
        sunlight=(2.6, (1, 0.90, 0.80), 0.10), front=(0.7, (0.70, 0.82, 1), (0.6, -0.7, 0.45)),
        seen=(1.5, 1.0, (0.72, 0.85, 1.04), 0.50), shines=0.66, air=((0.86, 0.93, 1), 0.0045),
        fires=[
            *trail((-1.35, 5.4, 1.10), (1.35, 13.0, 5.35), 110, 0.26, 0.62),
            ("blast", 7, (1.4, 12.9, 5.4), 2.7, 3.6),
            ("dirt", 8, (5.6, 10.8, 0.6), 2.6, 0),
            ("flame", 5, (6.4, 20.0, 1.0), 2.4, 2.4), *column((6.4, 20.2, 1.6), -0.03, 30, 2.4),
        ],
        beams=[*shots((-0.2, 7.0, 0.86), (3.0, 9.8, 0.9), 2)],
        sparks=[((1.4, 12.7, 5.2), 80, 2.4, 0.6), ((3.0, 9.6, 0.9), 24, 0.7, 0.8)],
        ruts=[((-4.5, 15.2), (-0.995, -0.10)), ((4.1, 10.2), (0.86, 0.50))],
        boulders=[((-4.4, 5.6, -0.1), 0.7), ((4.6, 5.4, -0.1), 0.6), ((12.0, 20.0, -0.3), 3.0), ((-13.0, 24.0, -0.3), 3.6)],
        plants=[("firsnow_a", (-8.6, 18.0), 1.3), ("firsnow_b", (-10.8, 20.5), 1.4), ("firsnow_c", (-6.9, 21.5), 1.3), ("firsnow_a", (11.8, 24.0), 1.5), ("firsnow_b", (14.8, 26.0), 1.5), ("firsnow_a", (17.2, 30.0), 1.6),
                ("firsnow_a", (-14.0, 27.0), 1.6), ("firsnow_b", (-3.6, 33.0), 1.5), ("firsnow_a", (-7.0, 36.0), 1.6), ("firsnow_a", (3.6, 38.0), 1.6), ("firsnow_b", (8.4, 40.0), 1.7)],
        scatter=[(("grass_snow", "twigs"), 26, (4.5, 16), 0.9), (("firsnow_a", "firsnow_b"), 80, (32, 90), 1.6)], snowfall=1500,
    ),
    # Highland Bastion: Demon armor in the ford.
    "mission_04": scene_of(
        MEADOW, "rustig_koppie_puresky", (-0.66, -0.12, 0.60),
        [
            ("al_turret", BLUE, (-3.5, 6.4, 0), (0.42, 1), {}),
            ("al_rifle", BLUE, (-1.75, 4.7, 0), (0.20, 1), {}),
            ("al_rifle", BLUE, (-0.85, 6.0, 0), (0.16, 1), {}),
            ("al_rocket", BLUE, (-2.35, 5.7, 0), (0.30, 1), {}),
            ("al_artillery", BLUE, (4.6, 7.4, 0), (-0.25, 1), dict(gun=24)),
            ("de_tank", RED, (0.5, 13.0, -0.36), (-0.12, -1), dict(turret=6)),
            ("de_tank", RED, (4.2, 15.6, -0.38), (-0.25, -1), dict(turret=-4)),
            ("de_buggy", RED, (-2.6, 15.6, -0.36), (0.12, -1), {}),
            ("de_hammer", RED, (1.6, 22.0, 0.05), (-0.05, -1), {}),
            ("de_walker", RED, (-3.4, 24.0, 0), (0.15, -1), {}),
            ("de_rocket", RED, (-0.6, 21.4, 0), (-0.05, -1), {}),
            ("de_rifle", RED, (4.0, 21.8, 0), (-0.1, -1), {}),
        ],
        eye=(0.1, 0.0, 1.85), look=(0.0, 1, -0.045), lens=28, focus=10.0, exposure=0.1,
        sunlight=(5.2, (1, 0.92, 0.78), 0.012), front=(0.4, (0.62, 0.76, 1), (0.6, -0.7, 0.4)),
        seen=(1.25, 1.3, (0.78, 0.95, 1.10), 0.60), shines=0.55, air=((0.86, 0.94, 1), 0.0014),
        fires=[
            ("blast", 3, (4.15, 9.2, 2.25), 1.3, 4.0),
            ("steam", 8, (2.3, 11.6, 0.35), 1.5, 0), ("steam", 6, (-0.2, 11.6, -0.1), 0.9, 0), ("steam", 6, (1.0, 11.6, -0.1), 0.9, 0),
            ("blast", 9, (6.4, 20.0, 1.2), 3.6, 3.0), *column((6.4, 20.4, 2.0), 0.03, 30, 2.4),
        ],
        beams=[*shots((-3.0, 7.9, 1.15), (-2.7, 14.6, 0.5), 2), *shots((-0.75, 6.7, 0.86), (0.2, 12.0, 0.6), 2)],
        spray=[((2.3, 11.6, -0.1), 700, 1.9, 3.2), ((-0.2, 11.5, -0.1), 160, 0.55, 1.2), ((1.1, 11.5, -0.1), 160, 0.55, 1.2), ((3.7, 14.1, -0.1), 160, 0.6, 1.2), ((-2.5, 14.2, -0.1), 160, 0.6, 1.2)],
        river=(9.6, 20.4, 0.10, 0.62), roads=[((0.6, 0.0), (0.02, 1), 2.6)],
        boulders=[((-5.6, 9.0, -0.2), 0.9), ((6.6, 10.4, -0.3), 0.9), ((7.6, 14.0, -0.5), 0.8), ((-6.0, 14.2, -0.5), 0.9), ((-7.4, 19.0, -0.3), 1.2), ((9.8, 20.0, -0.3), 1.5), ((2.9, 4.2, -0.08), 0.35)],
        plants=[("oak_a", (-8.6, 24.0), 1.5), ("oak_b", (-11.4, 27.0), 1.5), ("oak_c", (-13.5, 22.5), 1.4), ("oak_a", (9.6, 25.5), 1.6), ("oak_c", (12.8, 24.0), 1.5), ("oak_b", (15.0, 28.0), 1.6), ("oak_a", (6.4, 35.0), 1.6), ("oak_b", (-5.0, 38.0), 1.7),
                ("oak_c", (-9.5, 38.0), 1.7), ("oak_a", (0.0, 46.0), 1.8), ("oak_b", (12.0, 42.0), 1.8), ("oak_a", (20.0, 38.0), 1.7), ("oak_a", (-19.0, 34.0), 1.7)],
        scatter=[(("reed",), 46, "shore", 1.0), (("grass", "grass", "fern"), 420, (2.6, 9.4), 0.8), (("grass", "fern"), 260, (20.5, 32), 1.1), (("oak_a", "oak_b", "oak_c"), 110, (34, 90), 1.8)], mesas=0,
    ),
    # Twin Front: Chaos on both flanks, a storm above.
    "mission_05": scene_of(
        MEADOW, "industrial_sunset_puresky", (-0.34, 0.85, 0.20),
        [
            ("al_tank", BLUE, (-1.75, 9.2, 0), (-0.90, 0.42), dict(turret=-10)),
            ("al_tank", BLUE, (2.15, 9.6, 0), (0.90, 0.42), dict(turret=10)),
            ("al_rifle", BLUE, (1.05, 5.9, 0), (0.85, 0.52), {}),
            ("al_rifle", BLUE, (-1.05, 5.6, 0), (-0.85, 0.52), {}),
            ("al_rocket", BLUE, (0.05, 7.0, 0), (0.20, 0.98), {}),
            ("al_beam", BLUE, (0.3, 14.2, 0), (0.2, -1), {}),
            ("ch_tank", VIOLET, (-5.7, 12.4, 0), (0.80, -0.60), {}),
            ("ch_mirage", VIOLET, (-8.4, 16.4, 0), (0.80, -0.55), {}),
            ("ch_lance", VIOLET, (-4.2, 18.5, 0), (0.55, -0.82), {}),
            ("ch_mirage", VIOLET, (6.3, 12.8, 0), (-0.85, -0.52), {}),
            ("ch_tank", VIOLET, (8.8, 17.0, 0), (-0.80, -0.55), {}),
            ("ch_prism", VIOLET, (5.0, 19.0, 0), (-0.45, -0.88), {}),
            ("ch_gunship", VIOLET, (5.0, 15.0, 5.2), (-0.70, -0.70), {}),
            ("ch_drone", VIOLET, (-4.6, 13.5, 4.4), (0.7, -0.7), {}),
            ("ch_drone", VIOLET, (-2.0, 19.0, 6.4), (0.3, -0.95), {}),
        ],
        look=(0.0, 1, 0.14), exposure=0.25,
        sunlight=(4.6, (1, 0.52, 0.28), 0.02), front=(1.5, (0.66, 0.76, 1), (0.4, -0.8, 0.5)),
        seen=(1.5, 1.05, (1, 0.80, 0.80), 0.55), shines=0.55, air=((1, 0.72, 0.60), 0.0022),
        fires=[
            ("blast", 3, (-4.2, 10.3, 1.12), 1.1, 4.0), ("blast", 3, (4.6, 10.7, 1.12), 1.1, 4.0),
            ("blast", 9, (-7.6, 14.0, 0.8), 2.4, 3.0), ("blast", 8, (7.9, 14.4, 0.8), 2.2, 3.2),
            ("dirt", 7, (-6.8, 13.2, 0.5), 2.0, 0), ("dirt", 8, (7.4, 13.4, 0.5), 2.0, 0),
            ("flame", 6, (10.4, 22.0, 1.4), 3.0, 2.4), *column((10.4, 22.2, 2.0), 0.04, 32, 2.6),
        ],
        beams=[((4.5, 14.2, 4.8), (3.3, 10.5, 1.0), TEAL, 0.24, 8), ((0.25, 13.8, 3.45), (-5.3, 12.2, 1.0), WHITE_BLUE, 0.24, 9)],
        sparks=[((-5.3, 12.0, 1.0), 60, 1.6, 1.0), ((3.3, 10.4, 1.0), 40, 1.0, 1.0)],
        roads=[((0.0, 0.0), (0.0, 1), 2.4)],
        boulders=[((-4.0, 5.6, -0.1), 0.5), ((4.4, 5.8, -0.1), 0.5), ((13.0, 19.0, -0.3), 2.0), ((-13.0, 20.0, -0.3), 2.2)],
        plants=[("oak_a", (-12.0, 24.0), 1.6), ("oak_b", (-8.0, 29.0), 1.6), ("oak_c", (-15.5, 29.0), 1.7), ("oak_a", (14.5, 27.0), 1.6), ("oak_b", (9.0, 32.0), 1.6), ("oak_c", (18.0, 31.0), 1.7), ("oak_a", (2.0, 40.0), 1.8), ("oak_b", (-3.6, 42.0), 1.8)],
        scatter=[(("grass", "grass", "fern"), 420, (3.4, 14), 0.8), (("grass", "flowers"), 200, (10, 28), 1.1), (("oak_a", "oak_b", "oak_c"), 100, (34, 90), 1.8)], mesas=0,
    ),
    # Thunderbolt: the railgun and the command center of Demon at night.
    "mission_06": scene_of(
        SNOW, "overcast_soil_puresky", (-0.55, 0.50, 0.55),
        [
            ("al_railgun", BLUE, (2.35, 5.7, 0), (-0.26, 1), {}),
            ("al_tank", BLUE, (-3.7, 8.6, 0), (0.16, 1), dict(turret=-3)),
            ("al_rocket", BLUE, (-0.35, 7.2, 0), (0.0, 1), {}),
            ("al_rifle", BLUE, (-1.45, 5.6, 0), (0.10, 1), {}),
            ("al_fighter", BLUE, (5.6, 17.0, 6.6), (-0.30, 0.95), {}),
            ("al_fighter", BLUE, (-5.6, 21.0, 7.6), (-0.10, 1), {}),
            ("de_hq", RED, (-1.4, 21.5, 0), (0.12, -1), {}),
            ("de_cannon", RED, (-8.2, 17.5, 0), (0.45, -0.9), {}),
            ("de_cannon", RED, (5.4, 18.5, 0), (-0.25, -1), {}),
            ("de_power", RED, (9.4, 26.0, 0), (-0.3, -1), {}),
            ("de_refinery", RED, (-12.5, 27.0, 0), (0.4, -0.9), {}),
            ("de_tank", RED, (-4.6, 14.6, 0), (0.15, -0.97), dict(turret=4)),
        ],
        look=(0.0, 1, 0.13), exposure=0.85,
        sunlight=(0.9, (0.52, 0.68, 1), 0.03), front=(0.45, (0.55, 0.70, 1), (-0.5, -0.8, 0.5)),
        seen=(1.5, 1.1, (0.26, 0.40, 0.86), 0.24), shines=0.17, air=((0.62, 0.76, 1), 0.0028),
        fires=[
            ("blast", 9, (-0.2, 18.4, 2.2), 4.2, 4.4), ("blast", 14, (-3.2, 21.0, 4.8), 4.6, 2.4),
            ("flame", 5, (-4.0, 18.6, 1.0), 2.0, 3.4), ("flame", 9, (2.2, 18.8, 1.0), 1.8, 3.2), ("flame", 7, (8.6, 23.0, 1.2), 2.6, 3.4),
            *column((-1.8, 21.6, 4.6), -0.04, 32, 2.8), *column((8.6, 23.4, 1.8), -0.03, 30, 2.4),
            ("blast", 3, (-3.3, 11.3, 1.12), 1.2, 4.0),
        ],
        beams=[((1.72, 8.1, 1.27), (-0.2, 18.4, 2.2), WHITE_BLUE, 0.36, 14)],
        sparks=[((-0.2, 18.2, 2.2), 260, 4.6, 1.0), ((8.6, 23.0, 1.4), 70, 3.0, 2.4)],
        ruts=[((2.35, 5.7), (0.26, -1)), ((-3.7, 8.6), (-0.16, -1))],
        boulders=[((4.9, 5.6, -0.1), 0.7), ((-5.6, 6.0, -0.1), 0.7), ((12.6, 21.0, -0.3), 2.2)],
        plants=[("firsnow_a", (-9.8, 14.0), 1.3), ("firsnow_b", (-12.0, 17.0), 1.4), ("firsnow_a", (9.8, 15.0), 1.4), ("firsnow_b", (12.6, 17.5), 1.4), ("firsnow_a", (16.5, 27.0), 1.6), ("firsnow_a", (-19.0, 28.0), 1.7), ("firsnow_b", (4.4, 36.0), 1.8)],
        scatter=[(("grass_snow", "twigs"), 18, (4.5, 14), 0.9), (("firsnow_a", "firsnow_b"), 80, (34, 90), 1.6)], snowfall=700,
    ),
}

arguments = argparse.ArgumentParser()
arguments.add_argument("scene", choices=SCENES)
for name in ("kit", "repo", "fire", "skies", "out"):
    arguments.add_argument(name)
arguments.add_argument("--size", type=int, default=1920)
arguments.add_argument("--samples", type=int, default=160)
arguments = arguments.parse_args(sys.argv[sys.argv.index("--") + 1:])
here = SCENES[arguments.scene]
land = here.land
chance = np.random.default_rng(here.seed)
WATER = -0.12


def material(name):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    return mat, mat.node_tree.nodes, mat.node_tree.links


def node(nodes, kind, **values):
    new = nodes.new(kind)
    for key, value in values.items():
        setattr(new, key, value)
    return new


def picture(nodes, path, is_colour, **values):
    image = node(nodes, "ShaderNodeTexImage", image=bpy.data.images.load(path, check_existing=True), **values)
    image.image.colorspace_settings.name = "sRGB" if is_colour else "Non-Color"
    return image


def body_of(name, places, faces, mat=None):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(places, [], faces)
    body = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(body)
    if mat:
        mesh.materials.append(mat)
    return body


def smooth(x, low, high):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def river_depth(x, y):
    """How far the bed of the river lies below the ground around it."""
    if not here.river:
        return np.zeros_like(x)
    near, far, slope, depth = here.river
    t = y - slope * x + 0.35 * np.sin(x * 0.8) + 0.2 * np.sin(x * 2.1 + 1)
    # The ford in the middle is shallow.
    ford = 0.75 + 0.9 * smooth(abs(x - 1.0), 5, 10)
    return depth * ford * smooth(t, near, near + 2.6) * (1 - smooth(t, far - 3, far))


def relief(x, y):
    """Low waves, ruts of tracks and the river."""
    z = 0.05 * np.sin(x * 0.9 + 1.3 * np.sin(y * 0.4)) + 0.04 * np.sin(y * 1.7 + x * 0.6)
    z += 0.5 * np.clip((y - 24) / 60, 0, 1) * np.sin(x * 0.11 + 2) * np.sin(y * 0.09)
    for (a, b), (dx, dy) in here.ruts:
        for lane in (-0.72, 0.72):
            along = (x - a) * dx + (y - b) * dy
            beside = (x - a) * -dy + (y - b) * dx - lane
            rut = np.exp(-(beside / 0.2) ** 4) * (along > -1.2) * np.clip((14 - along) / 6, 0, 1)
            z -= rut * (0.05 + 0.022 * np.sign(np.sin(along * 26)))
    return z - river_depth(x, y)


def bare(x, y):
    """Where roads and ruts show the lower ground."""
    share = np.zeros_like(x)
    for (a, b), (dx, dy), half in here.roads:
        beside = abs((x - a) * dy - (y - b) * dx) + 0.4 * np.sin(y * 0.9) * np.sin(x * 1.3 + y * 0.5)
        share = np.maximum(share, 1 - smooth(beside, half * 0.6, half))
    return np.maximum(share, smooth(river_depth(x, y), 0.02, 0.10))


def plane(name, side, height):
    """A grid that is fine near the camera, with this height."""
    steps = np.linspace(-1, 1, side)
    across = np.sign(steps) * np.abs(steps) ** 2.2 * 90
    away = np.linspace(0, 1, side) ** 2.4 * 170 - 3
    x, y = np.meshgrid(across, away)
    places = np.stack([x, y, height(x, y)], -1).reshape(-1, 3)
    index = np.arange(side * side).reshape(side, side)
    faces = np.stack([index[:-1, :-1], index[:-1, 1:], index[1:, 1:], index[1:, :-1]], -1).reshape(-1, 4)
    body = body_of(name, places.tolist(), faces.tolist())
    body.data.polygons.foreach_set("use_smooth", [True] * len(faces))
    return body, x, y


def share_of(body, name, values):
    body.data.attributes.new(name, "FLOAT", "POINT").data.foreach_set("value", values.astype(np.float32).reshape(-1))


def ground():
    body, x, y = plane("ground", 700, relief)
    share_of(body, "bare", bare(x, y))
    mat, nodes, links = material("ground")
    shine = nodes["Principled BSDF"]
    where = node(nodes, "ShaderNodeTexCoord")
    noise = node(nodes, "ShaderNodeTexNoise")
    noise.inputs["Scale"].default_value, noise.inputs["Detail"].default_value = 0.16, 6
    links.new(where.outputs["Object"], noise.inputs["Vector"])
    patches = node(nodes, "ShaderNodeMapRange")
    patches.inputs[1].default_value, patches.inputs[2].default_value = (0.47, 0.56) if land is DESERT else (0.56, 0.66)
    links.new(noise.outputs[0], patches.inputs[0])
    road = node(nodes, "ShaderNodeAttribute", attribute_name="bare")
    edge = node(nodes, "ShaderNodeMath", operation="MAXIMUM")
    links.new(patches.outputs[0], edge.inputs[0])
    links.new(road.outputs["Fac"], edge.inputs[1])
    shown = []
    for layer, size in land.layers:
        scale = node(nodes, "ShaderNodeVectorMath", operation="SCALE")
        scale.inputs[3].default_value = 1 / size
        links.new(where.outputs["Object"], scale.inputs[0])
        pair = [picture(nodes, f"{arguments.repo}/assets/terrain/{land.folder}/{layer}_{kind}.jpg", kind == "colour") for kind in ("colour", "relief")]
        for image in pair:
            links.new(scale.outputs[0], image.inputs[0])
        shown.append(pair)

    def mix(pick):
        both = node(nodes, "ShaderNodeMix", data_type="RGBA")
        links.new(edge.outputs[0], both.inputs[0])
        links.new(shown[0][pick].outputs[0], both.inputs[6])
        links.new(shown[1][pick].outputs[0], both.inputs[7])
        return both.outputs[2]

    darker = node(nodes, "ShaderNodeMix", data_type="RGBA", blend_type="MULTIPLY")
    darker.inputs[0].default_value = 1
    darker.inputs[7].default_value = (*land.dim, 1)
    links.new(mix(0), darker.inputs[6])
    links.new(darker.outputs[2], shine.inputs["Base Color"])
    height = node(nodes, "ShaderNodeSeparateColor")
    links.new(mix(1), height.inputs[0])
    bump = node(nodes, "ShaderNodeBump")
    bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.9, 0.05
    links.new(height.outputs[2], bump.inputs["Height"])
    links.new(bump.outputs[0], shine.inputs["Normal"])
    shine.inputs["Roughness"].default_value = 0.9
    body.data.materials.append(mat)


def water():
    body, x, y = plane("water", 420, lambda x, y: np.full_like(x, WATER))
    share_of(body, "deep", np.clip(WATER - relief(x, y), -0.2, 1))
    mat, nodes, links = material("water")
    shine = nodes["Principled BSDF"]
    where, deep = node(nodes, "ShaderNodeTexCoord"), node(nodes, "ShaderNodeAttribute", attribute_name="deep")
    waves = node(nodes, "ShaderNodeTexNoise")
    waves.inputs["Scale"].default_value, waves.inputs["Detail"].default_value = 2.6, 5
    links.new(where.outputs["Object"], waves.inputs["Vector"])
    bump = node(nodes, "ShaderNodeBump")
    bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.35, 0.10
    links.new(waves.outputs[0], bump.inputs["Height"])
    links.new(bump.outputs[0], shine.inputs["Normal"])

    def between(value, low, high):
        new = node(nodes, "ShaderNodeMapRange", interpolation_type="SMOOTHSTEP")
        new.inputs[1].default_value, new.inputs[2].default_value = low, high
        links.new(value, new.inputs[0])
        return new.outputs[0]

    # Clear at the shore, blue-green where it is deep, and foam along the edge.
    foam = node(nodes, "ShaderNodeMath", operation="MULTIPLY")
    links.new(between(deep.outputs["Fac"], 0.10, 0.0), foam.inputs[0])
    links.new(between(waves.outputs[0], 0.46, 0.60), foam.inputs[1])
    colour = node(nodes, "ShaderNodeMix", data_type="RGBA")
    colour.inputs[6].default_value, colour.inputs[7].default_value = (0.018, 0.085, 0.085, 1), (0.8, 0.85, 0.85, 1)
    links.new(foam.outputs[0], colour.inputs[0])
    links.new(colour.outputs[2], shine.inputs["Base Color"])
    cover = node(nodes, "ShaderNodeMath", operation="MAXIMUM")
    links.new(between(deep.outputs["Fac"], -0.02, 0.55), cover.inputs[0])
    links.new(foam.outputs[0], cover.inputs[1])
    seen = node(nodes, "ShaderNodeMapRange")
    seen.inputs[3].default_value, seen.inputs[4].default_value = 0.42, 0.97
    links.new(cover.outputs[0], seen.inputs[0])
    links.new(seen.outputs[0], shine.inputs["Alpha"])
    shine.inputs["Roughness"].default_value, shine.inputs["IOR"].default_value = 0.06, 1.33
    body.data.materials.append(mat)


def stone_material():
    """Rough stone by the grain, or a photograph of a rock face on big walls; snow or moss on what lies flat."""
    made = []
    for has_picture in (False, True):
        mat, nodes, links = material("stone")
        shine = nodes["Principled BSDF"]
        where, place = node(nodes, "ShaderNodeTexCoord"), node(nodes, "ShaderNodeNewGeometry")
        grain = node(nodes, "ShaderNodeTexNoise")
        grain.inputs["Scale"].default_value, grain.inputs["Detail"].default_value = (0.7 if has_picture else 3), 10
        links.new((place.outputs["Position"] if has_picture else where.outputs["Object"]), grain.inputs["Vector"])
        ramp = node(nodes, "ShaderNodeValToRGB")
        for end, text in zip(ramp.color_ramp.elements, land.stone):
            end.color = (*linear(text), 1)
        links.new(grain.outputs[0], ramp.inputs[0])
        colour, high = ramp.outputs[0], grain.outputs[0]
        if has_picture:
            scale = node(nodes, "ShaderNodeVectorMath", operation="SCALE")
            scale.inputs[3].default_value = 1 / 5.5
            links.new(place.outputs["Position"], scale.inputs[0])
            face = picture(nodes, f"{arguments.repo}/assets/terrain/{land.wall}", True, projection="BOX", projection_blend=0.35)
            links.new(scale.outputs[0], face.inputs[0])
            both = node(nodes, "ShaderNodeMix", data_type="RGBA", blend_type="OVERLAY")
            both.inputs[0].default_value = 0.55
            links.new(face.outputs[0], both.inputs[6])
            links.new(colour, both.inputs[7])
            colour, high = both.outputs[2], face.outputs[0]
        if land.cover:
            up = node(nodes, "ShaderNodeSeparateXYZ")
            links.new(place.outputs["Normal"], up.inputs[0])
            lies = node(nodes, "ShaderNodeMath", operation="MULTIPLY_ADD")
            lies.inputs[1].default_value, lies.inputs[2].default_value = 0.6, -0.3
            links.new(grain.outputs[0], lies.inputs[0])
            total = node(nodes, "ShaderNodeMath", operation="ADD")
            links.new(up.outputs[2], total.inputs[0])
            links.new(lies.outputs[0], total.inputs[1])
            share = node(nodes, "ShaderNodeMapRange", interpolation_type="SMOOTHSTEP")
            share.inputs[1].default_value, share.inputs[2].default_value = 0.55, 0.75
            links.new(total.outputs[0], share.inputs[0])
            both = node(nodes, "ShaderNodeMix", data_type="RGBA")
            both.inputs[7].default_value = (*linear(land.cover), 1)
            links.new(share.outputs[0], both.inputs[0])
            links.new(colour, both.inputs[6])
            colour = both.outputs[2]
        links.new(colour, shine.inputs["Base Color"])
        shine.inputs["Roughness"].default_value = 0.92
        bump = node(nodes, "ShaderNodeBump")
        bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.6, (0.25 if has_picture else 0.06)
        links.new(high, bump.inputs["Height"])
        links.new(bump.outputs[0], shine.inputs["Normal"])
        made.append(mat)
    return made


def kinds_of(name):
    """The models of a file of the terrain, by name, out of the picture."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=f"{arguments.repo}/assets/terrain/{name}.glb")
    kinds = {o.name.split(".")[0]: o for o in bpy.data.objects if o not in before and o.type == "MESH"}
    for kind in kinds.values():
        kind.parent = None
        kind.hide_render = True
    return kinds


def put(kind, place, size, turn, mat, tall=1.0, is_fine=False):
    body = kind.copy()
    bpy.context.collection.objects.link(body)
    body.hide_render = False
    if mat and body.data.materials[:] != [mat]:
        body.data = body.data.copy()
        body.data.materials.clear()
        body.data.materials.append(mat)
    body.rotation_mode = "XYZ"
    body.location, body.rotation_euler, body.scale = place, (0, 0, turn), (size, size, size * tall)
    if is_fine:
        # Pieces that are drawn many times bigger than in the game get more shape.
        finer = body.modifiers.new("finer", "SUBSURF")
        finer.subdivision_type, finer.levels, finer.render_levels = "SIMPLE", 3, 3
        rough = body.modifiers.new("rough", "DISPLACE")
        rough.texture = bpy.data.textures.get("rough") or bpy.data.textures.new("rough", "CLOUDS")
        rough.texture.noise_scale, rough.texture.noise_depth = 0.9, 5
        rough.texture_coords, rough.strength = "GLOBAL", 0.55 / size
    return body


def stones():
    """Boulders and rubble, walls of rock, and mesas far away."""
    kinds = list(kinds_of("rocks").values())
    rough, face = stone_material()
    pick = lambda: kinds[chance.integers(len(kinds))]
    turn = lambda: chance.random() * 6.28
    for _ in range(260):
        away = 1.6 + chance.random() ** 2 * 26
        aside = (chance.random() * 2 - 1) * (1.2 + away * 0.8)
        if any(abs(aside - x) < 1.9 and abs(away - y) < 1.9 for _, _, (x, y, z), _, _ in here.cast if z < 0.5):
            continue
        put(pick(), (aside, away, float(relief(np.array(aside), np.array(away)))), 0.03 + 0.13 * chance.random() ** 3, turn(), rough)
    for place, size in here.boulders:
        put(pick(), place, size, turn(), rough, is_fine=size > 1)
    for i in range(here.mesas):
        angle = math.radians(-46 + i * 9.2 + chance.random() * 5)
        far = 105 + 45 * chance.random()
        put(pick(), (math.sin(angle) * far, math.cos(angle) * far, -4), 9 + 9 * chance.random(), turn(), rough, 1.3)
    if here.walls:
        pieces = list(kinds_of("cliffs").values())
        for start, end, height in here.walls:
            a, b = np.array(start), np.array(end)
            way = (b - a) / np.linalg.norm(b - a)
            right, at = np.array((way[1], -way[0])), 0.0
            while at < np.linalg.norm(b - a):
                size = height / 2.5 * (0.85 + 0.3 * chance.random())
                middle = a + way * at - right * (0.3 * size + 1.2 * chance.random())
                put(pieces[chance.integers(len(pieces))], (*middle, -0.3), size, math.atan2(way[1], way[0]) + 0.3 * (chance.random() - 0.5), face, 1.0, True)
                # The high ground behind, so that no sky shows through.
                put(pick(), (*(middle - right * 1.1 * size), height * 0.35), size * 1.5, turn(), face, 1.1, True)
                at += size * 2.2
                foot = a + way * at + right * 0.55 * size
                put(pick(), (*foot, -0.15), 0.5 + 0.9 * chance.random(), turn(), face, 1.0, True)


def plant_material():
    mat, nodes, links = material("leaves")
    shine = nodes["Principled BSDF"]
    leaf = picture(nodes, f"{arguments.repo}/assets/terrain/flora.png", True)
    shade = node(nodes, "ShaderNodeVertexColor")
    darker = node(nodes, "ShaderNodeMix", data_type="RGBA", blend_type="MULTIPLY")
    darker.inputs[0].default_value = 1
    links.new(leaf.outputs[0], darker.inputs[6])
    links.new(shade.outputs[0], darker.inputs[7])
    links.new(darker.outputs[2], shine.inputs["Base Color"])
    shine.inputs["Roughness"].default_value = 0.8
    through, both, clear, cut = (node(nodes, f"ShaderNode{kind}") for kind in ("BsdfTranslucent", "MixShader", "BsdfTransparent", "MixShader"))
    both.inputs[0].default_value = 0.35
    links.new(darker.outputs[2], through.inputs[0])
    links.new(shine.outputs[0], both.inputs[1])
    links.new(through.outputs[0], both.inputs[2])
    links.new(leaf.outputs[1], cut.inputs[0])
    links.new(clear.outputs[0], cut.inputs[1])
    links.new(both.outputs[0], cut.inputs[2])
    links.new(cut.outputs[0], nodes["Material Output"].inputs["Surface"])
    return mat


def plants():
    kinds, mat = kinds_of("flora"), plant_material()
    for kind in kinds.values():
        kind.data.materials.clear()
        kind.data.materials.append(mat)
    at = lambda x, y: float(relief(np.array(x), np.array(y)))
    for name, (x, y), size in here.plants:
        put(kinds[name], (x, y, at(x, y)), size, chance.random() * 6.28, None)
    for names, count, where, size in here.scatter:
        left = count
        for _ in range(count * 12):
            if not left:
                break
            if where == "shore":
                x = (chance.random() * 2 - 1) * 12
                y = here.river[chance.integers(2)] + here.river[2] * x + (chance.random() * 2 - 1) * 1.4
            else:
                y = where[0] + (where[1] - where[0]) * chance.random() ** 1.3
                x = (chance.random() * 2 - 1) * (1.5 + y * 0.85)
            x, y = np.array(x), np.array(y)
            depth = float(river_depth(x, y))
            is_free = all((x - a) ** 2 + (y - b) ** 2 > 2.2 for _, _, (a, b, c), _, _ in here.cast if c < 0.5)
            is_dry = 0.03 < depth < 0.34 if where == "shore" else depth < 0.03 and float(bare(x, y)) < 0.4
            if is_free and is_dry:
                left -= 1
                put(kinds[names[chance.integers(len(names))]], (float(x), float(y), at(x, y)), size * (0.7 + 0.6 * chance.random()), chance.random() * 6.28, None)


def fire(kind, number, place, width, heat):
    """A picture of the fire films on a card that faces the camera."""
    film = "puff" if kind == "steam" else kind
    frames = np.load(f"{arguments.fire}/{film}.npz")["frames"].astype(np.float32)
    frame = frames[number][::-1]
    glow = np.clip(frame[..., 1] / max(np.percentile(frames[..., 1], 99.7), 1e-6), 0, 1.2)
    grey = np.clip(frame[..., 0] / np.percentile(frames[..., 0][frames[..., 2] > 0.5], 99.5), 0, 1)
    size = len(frame)
    down, right = np.mgrid[:size, :size] / (size - 1) * 2 - 1
    fade = np.clip((1 - np.maximum(abs(down), abs(right))) * 8, 0, 1)
    is_dirt = film == "dirt"
    shade = np.array(linear({"dirt": land.dirt, "steam": "#dfe4e8"}.get(kind, "#4b4440")), np.float32)
    colour = np.zeros((size, size, 4), np.float32)
    colour[..., :3] = grey[..., None] * shade * (1.3 if is_dirt else 0.75) * (here.shines / 0.30) ** 0.5
    if heat:
        # Dull red at the edge, orange, and a white-yellow heart.
        heart = np.clip((glow - 0.45) / 0.55, 0, 1.3) ** 1.5
        colour[..., 0] += heat * (glow ** 1.6 + 1.6 * heart)
        colour[..., 1] += heat * (0.33 * glow ** 2.0 + 1.25 * heart)
        colour[..., 2] += heat * (0.02 * glow ** 3.0 + 0.38 * heart)
    hides = np.clip(frame[..., 2] * (0.75 if is_dirt else 1.15), 0, 1)
    colour[..., 3] = np.maximum(hides, np.clip(glow * 1.3, 0, 1) if heat else 0) * fade
    look = Vector(here.eye) - Vector(place)
    turn = Vector((look.x, look.y, look.z * 0.3)).to_track_quat("Z", "Y")
    if film == "puff":
        # No two puffs of a column are alike.
        torn = here.torn * (chance.random(4) * 2 - 1)
        turn = turn @ Quaternion((0, 0, 1), torn[3] * 1.2)
        place = tuple(Vector(place) + Vector(torn[:3]) * width * 0.16)
        width *= 1 + 0.18 * torn[0]
    card = body_of("fire", [(-0.5, -0.5, 0), (0.5, -0.5, 0), (0.5, 0.5, 0), (-0.5, 0.5, 0)], [(0, 1, 2, 3)], glowing(f"{kind}{number}", colour))
    card.data.uv_layers.new().data.foreach_set("uv", [0, 0, 1, 0, 1, 1, 0, 1])
    card.location, card.rotation_euler, card.scale, card.visible_shadow = place, turn.to_euler(), (width, width, width), False
    if heat:
        lamp(Vector(place) + look.normalized() * width * 0.2, heat * width * 90, (1, 0.45, 0.14), width * 0.2)


def glowing(name, colour):
    """A material that shows these pixels as light, with their alpha."""
    high, wide = colour.shape[:2]
    image = bpy.data.images.new(name, wide, high, alpha=True, float_buffer=True)
    image.colorspace_settings.name = "Non-Color"
    image.pixels.foreach_set(colour.astype(np.float32).reshape(-1))
    image.pack()
    image.alpha_mode = "CHANNEL_PACKED"
    mat, nodes, links = material(name)
    nodes.remove(nodes["Principled BSDF"])
    sheet = node(nodes, "ShaderNodeTexImage", image=image)
    shine, clear, both = node(nodes, "ShaderNodeEmission"), node(nodes, "ShaderNodeBsdfTransparent"), node(nodes, "ShaderNodeMixShader")
    links.new(sheet.outputs[0], shine.inputs[0])
    links.new(sheet.outputs[1], both.inputs[0])
    links.new(clear.outputs[0], both.inputs[1])
    links.new(shine.outputs[0], both.inputs[2])
    links.new(both.outputs[0], nodes["Material Output"].inputs["Surface"])
    return mat


def lamp(place, energy, colour, size):
    light_of = bpy.data.lights.new("lamp", "POINT")
    light_of.energy, light_of.color, light_of.shadow_soft_size = energy, colour, size
    thing = bpy.data.objects.new("lamp", light_of)
    bpy.context.collection.objects.link(thing)
    thing.location = place


def beam(start, end, colour, width, strength):
    """A ray: a bright heart in a coloured glow, on a ribbon that faces the camera."""
    a, b = Vector(start), Vector(end)
    side = (b - a).cross(Vector(here.eye) - a).normalized() * width / 2
    across = np.abs(np.linspace(-1, 1, 64))
    heart, glow = np.exp(-(across / 0.13) ** 2), np.exp(-(across / 0.42) ** 2) * np.clip((1 - across) * 5, 0, 1)
    colour_of = np.zeros((64, 4, 4), np.float32)
    white = 0.25 if colour == TRACER else 1
    colour_of[..., :3] = (heart[:, None, None] * (white + (1 - white) * np.array(colour)) + glow[:, None, None] * 0.55 * np.array(colour)) * strength
    colour_of[..., 3] = np.maximum(heart, glow * 0.5)[:, None]
    ribbon = body_of("beam", [tuple(p) for p in (a - side, b - side, b + side, a + side)], [(0, 1, 2, 3)], glowing("beam", colour_of))
    ribbon.data.uv_layers.new().data.foreach_set("uv", [0, 0, 1, 0, 1, 1, 0, 1])
    ribbon.visible_shadow = False
    if colour == TRACER:
        return
    for share in (0.04, 0.96):
        lamp(a.lerp(b, share) + Vector((0, 0, 0.1)), strength * width * 45, colour, 0.15)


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
    paint = mix(math_node("MULTIPLY", dust, 0.8 if land is DESERT else 0.6), paint, linear(land.dust))
    links.new(paint, shine.inputs["Base Color"])
    rough = shine.inputs["Roughness"].links[0].from_socket
    links.new(math_node("ADD", rough, math_node("MULTIPLY", dust, 0.4), True), shine.inputs["Roughness"])


def sparks(middle, count, reach, up, colour=(1, 0.22, 0.03), strength=5):
    """Thrown sparks, or drops of water."""
    mat, nodes, links = material("spark")
    nodes["Principled BSDF"].inputs["Emission Color"].default_value = (*colour, 1)
    nodes["Principled BSDF"].inputs["Emission Strength"].default_value = strength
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
    body_of("sparks", [tuple(c) for c in corners], faces, mat)


def snowfall(count):
    """Flakes in front of everything; the near ones are out of focus."""
    mat, nodes, links = material("flake")
    nodes["Principled BSDF"].inputs["Emission Color"].default_value = (0.85, 0.92, 1, 1)
    nodes["Principled BSDF"].inputs["Emission Strength"].default_value = 1.1 * here.shines
    corners, faces = [], []
    for _ in range(count):
        away = 1.2 + 20 * chance.random() ** 1.4
        at = np.array((here.eye[0] + (chance.random() * 2 - 1) * away * 0.75, away, here.eye[2] + (chance.random() * 2 - 0.9) * away * 0.5))
        size = 0.002 + 0.004 * chance.random() + 0.0003 * away
        start = len(corners)
        corners += [at + size * np.array((math.cos(i * math.pi / 4), 0, math.sin(i * math.pi / 4))) for i in range(8)]
        faces.append(tuple(range(start, start + 8)))
    body_of("flakes", [tuple(c) for c in corners], faces, mat)


def heaven():
    """The sky, turned until its sun stands where the light comes from."""
    world = bpy.data.worlds.new("w")
    bpy.context.scene.world = world
    world.use_nodes = True
    nodes, links = world.node_tree.nodes, world.node_tree.links
    image = bpy.data.images.load(f"{arguments.skies}/{here.sky}.hdr")
    wide, high = image.size
    pixels = np.empty(wide * high * 4, np.float32)
    image.pixels.foreach_get(pixels)
    bright = pixels.reshape(high, wide, 4)[high // 2:, :, :3].sum(-1)
    sun_in_sky = 2 * math.pi * (1 - (np.unravel_index(bright.argmax(), bright.shape)[1] + 0.5) / wide)
    where, turn = node(nodes, "ShaderNodeTexCoord"), node(nodes, "ShaderNodeMapping")
    turn.inputs["Rotation"].default_value = (0, 0, sun_in_sky - math.atan2(here.sun[1], here.sun[0]))
    sky = node(nodes, "ShaderNodeTexEnvironment", image=image)
    links.new(where.outputs["Generated"], turn.inputs["Vector"])
    links.new(turn.outputs[0], sky.inputs[0])
    # The camera sees it deeper and more colourful than it shines.
    gamma, saturation, tint, strength = here.seen
    deep, rich = node(nodes, "ShaderNodeGamma"), node(nodes, "ShaderNodeHueSaturation")
    deep.inputs["Gamma"].default_value = gamma
    rich.inputs["Saturation"].default_value = saturation
    links.new(sky.outputs[0], deep.inputs[0])
    links.new(deep.outputs[0], rich.inputs["Color"])
    toned = node(nodes, "ShaderNodeMix", data_type="RGBA", blend_type="MULTIPLY")
    toned.inputs[0].default_value = 1
    toned.inputs[7].default_value = (*tint, 1)
    links.new(rich.outputs[0], toned.inputs[6])
    seen, plain = nodes["Background"], node(nodes, "ShaderNodeBackground")
    links.new(toned.outputs[2], seen.inputs[0])
    links.new(sky.outputs[0], plain.inputs[0])
    seen.inputs[1].default_value, plain.inputs[1].default_value = strength, here.shines
    ray, both = node(nodes, "ShaderNodeLightPath"), node(nodes, "ShaderNodeMixShader")
    links.new(ray.outputs["Is Camera Ray"], both.inputs[0])
    links.new(plain.outputs[0], both.inputs[1])
    links.new(seen.outputs[0], both.inputs[2])
    links.new(both.outputs[0], nodes["World Output"].inputs["Surface"])
    energy, colour, angle = here.sunlight
    light("SUN", "sun", energy, colour, here.sun, angle)
    energy, colour, way = here.front
    light("SUN", "front", energy, colour, way, 0.25)


def haze():
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 90, 15))
    box = bpy.context.object
    box.scale = (260, 190, 32)
    mat, nodes, links = material("haze")
    nodes.remove(nodes["Principled BSDF"])
    air = node(nodes, "ShaderNodeVolumeScatter")
    colour, density = here.air
    air.inputs["Color"].default_value = (*colour, 1)
    air.inputs["Density"].default_value, air.inputs["Anisotropy"].default_value = density, 0.6
    links.new(air.outputs[0], nodes["Material Output"].inputs["Volume"])
    box.data.materials.append(mat)


bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
ground()
stones()
if here.river:
    water()
if here.plants or here.scatter:
    plants()
for name, team, place, (dx, dy), pose in here.cast:
    body, _ = figure(arguments.kit, name, team, {**dict(gait=0.3, open=0.0, work=0.4), **pose})
    body.location = place
    body.rotation_euler = (0, 0, math.atan2(-dx, dy))
for mat in list(bpy.data.materials):
    if mat.name.split(".")[0] in {row[0] for row in here.cast}:
        weather(mat)
for row in here.fires:
    fire(*row)
for row in here.beams:
    beam(*row)
for row in here.sparks:
    sparks(*row)
for row in here.spray:
    sparks(*row, colour=(0.80, 0.90, 0.95), strength=0.5)
if here.snowfall:
    snowfall(here.snowfall)
heaven()
haze()

lens = bpy.data.cameras.new("c")
lens.lens, lens.sensor_width = here.lens, 36
lens.dof.use_dof, lens.dof.focus_distance, lens.dof.aperture_fstop = True, here.focus, 6.3
camera = bpy.data.objects.new("c", lens)
bpy.context.collection.objects.link(camera)
camera.location = here.eye
camera.rotation_euler = (-Vector(here.look)).to_track_quat("Z", "Y").to_euler()
scene.camera = camera
render = scene.render
render.resolution_x, render.resolution_y = arguments.size, arguments.size * 9 // 16
render.engine = "CYCLES"
scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = "CPU", arguments.samples, True
scene.cycles.max_bounces, scene.cycles.volume_bounces, scene.cycles.transparent_max_bounces = 6, 1, 24
scene.view_settings.view_transform = "AgX"
scene.view_settings.look = "AgX - High Contrast"
scene.view_settings.exposure = here.exposure
render.filepath = arguments.out
bpy.ops.render.render(write_still=True)

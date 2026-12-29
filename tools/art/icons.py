"""The icon of the game, a tank in the desert light: blender -b -P icons.py -- <built models> <web/icons>

The same picture twice: whole for systems that cut icons into their own shapes, closer and with round
corners for the others."""
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cameos import shoot

SIDE = 1024
# Part of the picture in which nothing is cut off.
SAFE = 0.66
DESERT = ("#1f62d0", "#c9812f", "#30150a", "#ffe0b0")

folder, out = sys.argv[sys.argv.index("--") + 1:][:2]
whole = f"{out}/maskable-512.png"
shoot(folder, "al_tank", whole, look=DESERT, side=SIDE, fill=0.88 * SAFE)
near, corner = int(SIDE * SAFE), int(SIDE * SAFE * 0.18)
crop = ["magick", whole, "-gravity", "center", "-crop", f"{near}x{near}+0+0", "+repage"]
shape = f"roundrectangle 0,0 {near - 1},{near - 1} {corner},{corner}"
round_corners = ["(", "-size", f"{near}x{near}", "xc:none", "-fill", "white", "-draw", shape, ")",
                 "-alpha", "off", "-compose", "CopyOpacity", "-composite"]
# Apple's systems round the corners themselves.
for side, finish in ((512, round_corners), (192, round_corners), (180, [])):
    end = ["-resize", f"{side}x{side}", "-strip", f"{out}/icon-{side}.png"]
    subprocess.run(crop + finish + end, check=True)
subprocess.run(["magick", whole, "-resize", "512x512", "-strip", whole], check=True)

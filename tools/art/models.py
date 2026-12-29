"""All unit and building models: where they come from, how large they are, and which parts move.

raw      name of the generated model            turn    degrees until the front looks along +y
size     metres along the axis `along` (y)      faces   triangles to keep          atlas   texture size
parts    kind, pivot, parent and the boxes (low corner, high corner) that belong to the part
"""

FACTIONS = {
    # marker colour of the team panels and colour of what glows: hue, half width, least saturation, least brightness
    'alliance': dict(team=(318, 34, .38, .25), glow=(188, 20, .45, .62)),
    'demon': dict(team=(318, 30, .45, .30), glow=(26, 22, .78, .80)),
    'chaos': dict(team=(112, 34, .40, .35), glow=(174, 22, .50, .55)),
}

ALL = 99.

MODELS = {
    'al_tank': dict(raw='al_tank_a', faction='alliance', size=2.45, faces=7000),
}

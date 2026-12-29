"""How the game moves the parts of a model. The same rules as `pose_of` in assets/shaders/figure.wgsl."""
import math
import numpy as np

REST = dict(turret=0., gun=0., recoil=0., travel=0., steer=0., gait=0., work=0., open=0.)


def turn(axis, degrees):
    a = np.asarray(axis, float); a = a / np.linalg.norm(a); t = math.radians(degrees); c, s = math.cos(t), math.sin(t); x, y, z = a
    return np.array([[c + x * x * (1 - c), x * y * (1 - c) - z * s, x * z * (1 - c) + y * s], [y * x * (1 - c) + z * s, c + y * y * (1 - c), y * z * (1 - c) - x * s], [z * x * (1 - c) - y * s, z * y * (1 - c) + x * s, c + z * z * (1 - c)]])


def own(part, side, pose):
    """Rotation and shift of one part in its own frame. side is -1 for the mirrored half: it moves as in a mirror if the pivot lies beside the middle line, otherwise both halves are one piece."""
    if abs(part['pivot'][0]) < 1e-4: side = 1
    p = {**REST, **pose}; kind, value, axis = part['kind'], part['value'], np.asarray(part['axis'], float); I = np.eye(3); none = np.zeros(3); wave = lambda f: math.sin(2 * math.pi * f)
    swing = lambda: 22 * wave(p['gait'] + value + (.5 if side < 0 else 0)); bend = lambda: -38 * max(0., math.cos(2 * math.pi * (p['gait'] + value + (.5 if side < 0 else 0))))
    mirror = np.array([side, 1., 1.]) if side < 0 else np.ones(3)
    about = lambda degrees: turn(axis * mirror, degrees * side)  # the mirrored half moves as in a mirror
    if kind == 'turret': return turn(axis, p['turret']), none
    if kind == 'gun': return turn(axis, p['gun']), turn(axis, p['gun']) @ np.array([0, -p['recoil'] * value, 0])
    if kind == 'wheel': return turn(axis, -math.degrees(p['travel'] / value)), none
    if kind == 'steer': return turn((0, 0, 1), p['steer']) @ turn(axis, -math.degrees(p['travel'] / value)), none
    if kind == 'spin': return about(360 * value * p['work']), none
    if kind == 'leg': return turn(axis, swing()), none
    if kind == 'shin': return turn(axis, bend()), none
    if kind == 'foot': return turn(axis, -swing() - bend()), none
    if kind == 'sway': return about(value * wave(.35 * p['work'])), none
    if kind == 'pump': return I, axis * mirror * value * (.5 - .5 * math.cos(2 * math.pi * .8 * p['work']))
    if kind == 'float': return about(30 * p['work']), axis * mirror * value * wave(.25 * p['work'])
    if kind == 'door': return I, axis * mirror * value * p['open']
    if kind == 'lid': return about(value * p['open']), none
    return I, none


def apply(parts, position, normal, part, side, pose):
    position, normal = position.copy(), normal.copy()
    for i in range(len(parts)):
        for s in (1, -1):
            pick = (part == i) & (side == s)
            if not pick.any(): continue
            P, N, k = position[pick], normal[pick], i
            while k >= 0:
                R, shift = own(parts[k], s, pose); pivot = np.asarray(parts[k]['pivot'], float) * ([s, 1, 1]); P = (P - pivot) @ R.T + pivot + shift; N = N @ R.T; k = parts[k]['parent']
            position[pick], normal[pick] = P, N
    return position, normal

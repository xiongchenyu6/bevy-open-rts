"""Soldiers: a body with the skeleton of the animation library, a weapon of the kit, and the library's movements as pictures of all bones.

blender -b -P soldiers.py -- <rigged bodies> <clips.glb> <out dir> <id>...  ->  <out>/<id>.npz, <id>_colour.png, <id>_surface.png, <id>_mask.png

The arrays hold the soldier twice: `position`, `normal` stand and aim (portraits, title picture), `rest`, `rest_normal` with `bones`, `share` and
`frames` are for the game (pack.py). Bodies come from the picture-to-3D route, rigged with rig_human.py; clips.glb holds the clips named in CLIPS."""
import json, math, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy, numpy as np
from mathutils import Matrix, Vector
import weapons

# marker colour of the team's areas and colour of what glows: hue, half width, least saturation, least brightness
MARKERS = {'al': dict(team=[(318, 34, .30, .25)], glow=(180, 24, .40, .45)), 'de': dict(team=[(318, 32, .36, .22)], glow=(24, 20, .80, .72)), 'ch': dict(team=[(112, 34, .34, .28)], glow=(174, 22, .50, .50))}
CREST = ((-.034, -.3, 1.50), (.034, .3, 1.9))  # a stripe over the helmet
BACK_PLATE = ((-.12, .05, 1.17), (.12, .3, 1.40))
SOLDIERS = {  # body, height in the game, weapon, roughness and metal of the body; how much lighter its paint gets, other marker colours, boxes (low, high) that get the team's colour too, hose from the back to the weapon
    'al_rifle': dict(body='al_rifle_b', height=1.18, weapon=weapons.carbine, rough=.48, metal=.05, zones=[CREST, BACK_PLATE]),
    'al_rocket': dict(body='al_rocket_b', height=1.20, weapon=weapons.hornets, rough=.48, metal=.05, team=[(318, 34, .30, .25), (222, 26, .34, .16)]),
    'de_rifle': dict(body='de_rifle_a', height=1.18, weapon=weapons.drum_gun, rough=.72, metal=.0, light=1.7),
    'de_rocket': dict(body='de_rocket_b', height=1.22, weapon=weapons.stovepipe, rough=.50, metal=.30, light=1.6, zones=[CREST]),
    'de_flame': dict(body='de_flame_b', height=1.22, weapon=weapons.flame_lance, rough=.66, metal=.05, light=1.3, zones=[CREST], hose=(.10, -.26, 1.12)),
    'ch_rifle': dict(body='ch_rifle_a', height=1.18, weapon=weapons.thorn, rough=.40, metal=.0, light=1.6, zones=[BACK_PLATE]),
    'ch_rocket': dict(body='ch_rocket_a', height=1.24, weapon=weapons.shard, rough=.40, metal=.0, light=1.6),
}
CLIPS = {'idle': (10, True), 'run': (30, True), 'aim': (10, True), 'fall_turning': (20, False), 'fall_backwards': (20, False), 'collapse': (20, False)}  # pictures per second, and whether it goes round
SOURCE = {'idle': 'idle', 'run': 'run', 'aim': 'fire', 'fall_turning': 'fallb', 'fall_backwards': 'fallc', 'collapse': 'falld'}
# what lifts with the weapon comes last
BONES = ['pelvis'] + [f'{n}_{s}' for s in 'lr' for n in ('thigh', 'calf', 'foot', 'ball')] + ['spine_01', 'spine_02', 'spine_03', 'neck_01', 'head'] + [f'{n}_{s}' for s in 'lr' for n in ('clavicle', 'upperarm', 'lowerarm', 'hand')]
UPPER = BONES.index('spine_02')
ATLAS, BODY = 1024, 768  # the weapon has the corner beside the body
TALL = 1.75
BACK = Matrix.Diagonal((-1, -1, 1, 1))  # the library looks along -y


def hsv(rgb):
    high, low = rgb.max(-1), rgb.min(-1); d = np.maximum(high - low, 1e-6); r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    h = np.where(high == r, ((g - b) / d) % 6, np.where(high == g, (b - r) / d + 2, (r - g) / d + 4)) * 60
    return h, (high - low) / np.maximum(high, 1e-6), high


def ramp(x, a, b):
    t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)


def by_hue(h, s, v, rule):
    centre, width, sat, value = rule; away = np.abs((h - centre + 180) % 360 - 180)
    return ramp(away, width * 1.35, width * .8) * ramp(s, sat * .7, sat * 1.1) * ramp(v, value * .75, value * 1.05)


def masks(paint, rules, extra):
    """The paint without the marker colours, the share of the team's colour, and what glows. `extra` is where the team's colour goes besides."""
    h, s, v = hsv(paint); team = np.maximum(np.max([by_hue(h, s, v, r) for r in rules['team']], 0), extra); glow = by_hue(h, s, v, rules['glow']) * (1 - team)
    grey = v * .62 + paint.mean(-1) * .38; shade = grey / max(np.median(grey[team > .8]), .2) if (team > .8).any() else grey
    near = np.max([by_hue(h, s, v, (hue, width * 1.3, sat * .32, .05)) for hue, width, sat, _ in rules['team']], 0); calm = paint + (grey[..., None] * .92 - paint) * near[..., None] * .8
    return np.clip(calm + (np.clip(shade * .84, .05, 1)[..., None] - calm) * team[..., None], 0, 1), team, glow


def picture(image, size):
    if image.size[0] != size: image.scale(size, size)
    px = np.empty(size * size * 4, np.float32); image.pixels.foreach_get(px); return px.reshape(size, size, 4)[::-1, :, :3]


def baked(o, size, kind, source=None):
    """A picture of the body's surface: what the light reaches (AO), or what `source` gives (EMIT)."""
    sc = bpy.context.scene; sc.render.engine = 'CYCLES'; sc.cycles.device = 'CPU'; sc.cycles.samples = 24 if kind == 'AO' else 1; sc.render.bake.margin = 6; sc.world = sc.world or bpy.data.worlds.new('w')
    image = bpy.data.images.new(kind, size, size, float_buffer=True); image.colorspace_settings.name = 'Non-Color'
    mat = bpy.data.materials.new(kind); mat.use_nodes = True; n, l = mat.node_tree.nodes, mat.node_tree.links; q = n.new('ShaderNodeTexImage'); q.image = image; n.active = q
    if source: light = n.new('ShaderNodeEmission'); l.new(n.new('ShaderNodeNewGeometry').outputs[source], light.inputs[0]); l.new(light.outputs[0], n['Material Output'].inputs[0])
    o.data.materials.clear(); o.data.materials.append(mat); bpy.ops.object.select_all(action='DESELECT'); o.select_set(True); bpy.context.view_layer.objects.active = o; bpy.ops.object.bake(type=kind); return picture(image, size)


def zones_of(o, size, boxes):
    """1 inside the boxes, on the body as it rests."""
    if not boxes: return np.zeros((size, size), np.float32)
    at = baked(o, size, 'EMIT', 'Position'); inside = lambda lo, hi: np.min([ramp(at[..., i], lo[i] - .003, lo[i] + .003) * ramp(at[..., i], hi[i] + .003, hi[i] - .003) for i in range(3)], 0)
    return np.max([inside(*box) for box in boxes], 0)


def arm_soldier(spec):
    """The weapon's arrays and its three pictures."""
    m = spec['weapon'](); arrays, colour, surface = m.finish(ATLAS - BODY, samples=12, dirt=.35, ground=-.5)
    f = lambda a: a.astype(np.float32) / 255
    return arrays, m.marks, f(colour[..., :3]), f(np.dstack([surface[..., 0], surface[..., 1], surface[..., 3]])), f(np.dstack([colour[..., 3], surface[..., 2]]))


def corners(o):
    """Places, normals, uv, bones and share of the first one, for every corner of every triangle, in the armature's world."""
    me = o.data; me.calc_loop_triangles(); w = o.matrix_world; loops = np.array([l for t in me.loop_triangles for l in t.loops]); vert = np.array([l.vertex_index for l in me.loops])[loops]
    co = np.array([w @ v.co for v in me.vertices]); normal = np.array([(w.to_3x3() @ n.vector).normalized() for n in me.corner_normals])[loops]
    uv = np.empty(len(me.loops) * 2, np.float32); me.uv_layers.active.data.foreach_get('uv', uv); names = [g.name for g in o.vertex_groups]; weight = np.zeros((len(me.vertices), len(BONES)))
    for v in me.vertices:
        for g in v.groups:
            if names[g.group] in BONES: weight[v.index, BONES.index(names[g.group])] += g.weight
    two = np.argsort(-weight, 1)[:, :2]; own = np.take_along_axis(weight, two, 1); share = own[:, 0] / np.maximum(own.sum(1), 1e-9)
    return co[vert], normal, uv.reshape(-1, 2)[loops], two[vert], share[vert]


def bones_at(arm, rest):
    """What moves each bone from the rest to where it is now, in the world."""
    w = arm.matrix_world; return [w @ arm.pose.bones[n].matrix @ rest[n] for n in BONES]


def blended(turns, bones, share, points, normals):
    M = np.array([np.array(t) for t in turns]); out = np.zeros_like(points); up = np.zeros_like(normals)
    for k, w in ((0, share), (1, 1 - share)):
        T = M[bones[:, k]]; out += w[:, None] * (np.einsum('nij,nj->ni', T[:, :3, :3], points) + T[:, :3, 3]); up += w[:, None] * np.einsum('nij,nj->ni', T[:, :3, :3], normals)
    return out, up / np.maximum(np.linalg.norm(up, axis=1, keepdims=True), 1e-9)


def unblended(turns, bones, share, points, normals):
    """Where places have to rest so that they are here in this pose."""
    M = np.array([np.array(t) for t in turns]); T = share[:, None, None] * M[bones[:, 0]] + (1 - share)[:, None, None] * M[bones[:, 1]]; back = np.linalg.inv(T)
    up = np.einsum('nji,nj->ni', T[:, :3, :3], normals); return np.einsum('nij,nj->ni', back[:, :3, :3], points) + back[:, :3, 3], up / np.maximum(np.linalg.norm(up, axis=1, keepdims=True), 1e-9)


def hose(start, end, radius=.022, sides=6, steps=9):
    """A pipe that sags from the back to the weapon: corners, normals and how much each belongs to the weapon."""
    a, b = Vector(start), Vector(end); path = [a.lerp(b, i / steps) + Vector((.12, 0, -.16)) * 4 * (i / steps) * (1 - i / steps) for i in range(steps + 1)]; rows, outs = [], []
    for i, p in enumerate(path):
        d = (path[min(i + 1, steps)] - path[max(i - 1, 0)]).normalized(); u = (Vector((1, 0, 0)) - d * d.x).normalized(); w = d.cross(u); out = [u * math.cos(2 * math.pi * k / sides) + w * math.sin(2 * math.pi * k / sides) for k in range(sides)]
        rows.append([p + q * radius for q in out]); outs.append(out)
    P, N, W = [], [], []
    for i in range(steps):
        for k in range(sides):
            j = (k + 1) % sides
            for r, c in ((i, k), (i, j), (i + 1, j), (i, k), (i + 1, j), (i + 1, k)): P.append(rows[r][c]); N.append(outs[r][c]); W.append(ramp(r / steps, .15, .85))
    return np.array(P), np.array(N), np.array(W)


def clip_of(arm, acts, name):
    act = acts[SOURCE[name]]; arm.animation_data.action = act
    if act.slots: arm.animation_data.action_slot = act.slots[0]
    a, b = act.frame_range; pace, loops = CLIPS[name]; seconds = (b - a) / 30; count = max(1, round(seconds * pace)); return [a + (b - a) * i / (count if loops else max(count - 1, 1)) for i in range(count)], count / seconds


def show(frame):
    bpy.context.scene.frame_set(int(frame), subframe=frame % 1); bpy.context.view_layer.update()


def build(bodies, clips, out, name):
    spec = SOLDIERS[name]; gun, marks, gun_paint, gun_surface, gun_mask = arm_soldier(spec)
    bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene; sc.render.fps = 30
    bpy.ops.import_scene.gltf(filepath=clips); acts = {a.name.replace('_Armature', ''): a for a in bpy.data.actions}
    for o in list(bpy.data.objects): bpy.data.objects.remove(o)
    bpy.ops.import_scene.gltf(filepath=f'{bodies}/{spec["body"]}.glb'); arm = next(o for o in sc.objects if o.type == 'ARMATURE'); body = next(o for o in sc.objects if o.type == 'MESH' and o.find_armature()); arm.animation_data_create()
    w = arm.matrix_world; rest = {n: arm.data.bones[n].matrix_local.inverted() @ w.inverted() for n in BONES}; joint = {n: w @ arm.data.bones[n].head_local for n in BONES}
    P, N, UV, bones, share = corners(body); shade = baked(body, BODY, 'AO')[..., 0]; rules = {**MARKERS[name[:2]], **({'team': spec['team']} if 'team' in spec else {})}
    paint, team, glow = masks(picture(bpy.data.images.load(f'{bodies}/{spec["body"]}.webp'), BODY), rules, zones_of(body, BODY, spec.get('zones'))); paint = 1 - (1 - paint) ** spec.get('light', 1.)
    size = float(spec['height'] / P[:, 2].max())

    # the weapon lies in the right hand while the soldier aims
    show(clip_of(arm, acts, 'aim')[0][0]); aim = bones_at(arm, rest); hand = arm.pose.bones['hand_r']; palm = w @ (hand.head + (hand.tail - hand.head).normalized() * .085)
    held = Matrix.Translation(palm) @ BACK; weapon = np.array(held); n = len(gun['position']); right = np.full((n, 2), BONES.index('hand_r'))
    GP, GN = gun['position'] @ weapon[:3, :3].T + weapon[:3, 3], gun['normal'] @ weapon[:3, :3].T; RP, RN = unblended(aim, right, np.ones(n), GP, GN)
    corner = lambda uv, x, side: np.c_[(x + uv[:, 0] * side) / ATLAS, 1 - (1 - uv[:, 1]) * side / ATLAS]
    P, N, UV, bones, share = np.vstack([P, RP]), np.vstack([N, RN]), np.vstack([corner(UV, 0, BODY), corner(gun['uv'], BODY, ATLAS - BODY)]), np.vstack([bones, right]), np.r_[share, np.ones(n)]
    if 'hose' in spec:
        HP, HN, HW = hose(BACK @ Vector(spec['hose']), held @ Vector((.02, -.20, .06))); both = np.tile([BONES.index('hand_r'), BONES.index('spine_03')], (len(HP), 1)); RP, RN = unblended(aim, both, HW, HP, HN)
        dark = np.tile([(BODY + 8) / ATLAS, (ATLAS - BODY - 40) / ATLAS], (len(HP), 1)); P, N, UV, bones, share = np.vstack([P, RP]), np.vstack([N, RN]), np.vstack([UV, dark]), np.vstack([bones, both]), np.r_[share, HW]

    # every clip as pictures of all bones, in the frame of the kit and at the size of the game
    frames, table = [], []; toe = [BONES.index('ball_l'), BONES.index('ball_r')]; K = np.diag([-1., -1., 1.])
    for clip in CLIPS:
        times, pace = clip_of(arm, acts, clip); first = len(frames); feet = []
        for t in times:
            show(t); turns = bones_at(arm, rest); row = []; feet.append([np.array(turns[i] @ joint[BONES[i]]) for i in toe])
            for m in turns:
                q = m.to_quaternion(); v = K @ np.array([q.x, q.y, q.z]); row.append([*v, q.w, *(K @ np.array(m.translation) * size)])
            frames.append(row)
        # the way of a run: how fast the foot that is on the ground goes back under the body
        feet = np.array(feet); back = np.roll(feet, -1, 0)[..., 1] - feet[..., 1]; low = np.argmin(feet[..., 2], 1); way = float(np.median(back[np.arange(len(low)), low]) * len(times) * size) if clip == 'run' else 0.
        table.append(dict(name=clip, first=first, frames=len(times), pace=float(pace), loops=CLIPS[clip][1], way=way))
    show(clip_of(arm, acts, 'aim')[0][0]); stand, up = blended(aim, bones, share, P, N); kit = lambda x: x @ K.T
    colour = np.full((ATLAS, ATLAS, 3), .1, np.float32); surface = np.full((ATLAS, ATLAS, 3), (.7, .0, 1.), np.float32); mask = np.zeros((ATLAS, ATLAS, 3), np.float32); c = slice(0, ATLAS - BODY); r = slice(BODY, ATLAS)
    colour[:BODY, :BODY] = paint; surface[:BODY, :BODY] = np.dstack([np.full_like(shade, spec['rough']), np.full_like(shade, spec['metal']) * (1 - team), .25 + .75 * shade]); mask[:BODY, :BODY, 0], mask[:BODY, :BODY, 1] = team, glow
    colour[c, r], surface[c, r], mask[c, r, :2] = gun_paint, gun_surface, gun_mask
    from build import save
    byte = lambda a: np.clip(a * 255 + .5, 0, 255).astype(np.uint8); half = lambda a: a.reshape(ATLAS // 2, 2, ATLAS // 2, 2, 3).mean((1, 3))
    save(f'{out}/{name}_colour.png', byte(colour)); save(f'{out}/{name}_surface.png', byte(half(surface))); save(f'{out}/{name}_mask.png', byte(half(mask)))
    inverse = np.array(aim[BONES.index('hand_r')].inverted() @ held); place = lambda m, at: (m[:3, :3] @ np.array(at) + m[:3, 3]); aimed, rested = [], []
    for q in marks:
        aimed.append(dict(q, at=[float(x) for x in kit(place(weapon, q['at'])) * size], part=0, aim=[0, 1, 0]))
        rested.append(dict(q, at=[float(x) for x in kit(place(inverse, q['at'])) * size], part=BONES.index('hand_r'), aim=[float(x) for x in kit(inverse[:3, :3] @ np.array([0, 1, 0]))]))
    zero = np.zeros(len(P), np.float32); f = np.float32
    np.savez_compressed(f'{out}/{name}.npz', position=(kit(stand) * size).astype(f), normal=kit(up).astype(f), uv=UV.astype(f), part=zero, flag=zero, side=zero + 1, belt=np.zeros((len(P), 2), f),
                        parts=json.dumps([dict(name='body', kind='body', parent=-1, pivot=(0, 0, 0), axis=(0, 0, 1), value=0.)]), marks=json.dumps(aimed),
                        rest=(kit(P) * size).astype(f), rest_normal=kit(N).astype(f), bones=bones.astype(np.uint8), share=share.astype(f), frames=np.array(frames, f), clips=json.dumps(table), rest_marks=json.dumps(rested),
                        waist=(kit(np.array(joint['spine_02'])) * size).astype(f), upper=UPPER)
    print(f'SOLDIER {name}: {len(P) // 3} triangles ({n // 3} weapon), {len(frames)} pictures of {len(BONES)} bones, a step cycle of {table[1]["way"]:.2f} m, team {team.mean():.3f}, glow {glow.mean():.3f}, hands {np.round(np.array(palm), 2).tolist()}')


if __name__ == '__main__':
    bodies, clips, out, *names = sys.argv[sys.argv.index('--') + 1:]; os.makedirs(out, exist_ok=True)
    for name in names: build(bodies, clips, out, name)

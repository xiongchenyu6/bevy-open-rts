"""Packs built models for the game: python pack.py <built dir> <assets/units> [<id>...]   ->  <id>.model

A .model file: b'RTM1', length of the head (u32), head (JSON), then the arrays the head describes one after another:
  vertices  10 x u16: position (over the box in the head), way along the belt in mm, normal (octahedral), uv, part, flags (1 belt, 2 mirrored half, 4 outer edge of the belt)
  indices   u16 or u32
  pictures  three JPEGs: paint; roughness, metal, shade; team, glow
The game's frame is x right, y up, -z forward."""
import io, json, os, struct, sys
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

KINDS = ['body', 'turret', 'gun', 'wheel', 'steer', 'track', 'spin', 'leg', 'shin', 'foot', 'sway', 'pump', 'float', 'door', 'lid']  # as in kit.py


def game(v): v = np.asarray(v, float); return np.stack([v[..., 0], v[..., 2], -v[..., 1]], -1)


def octahedral(n):
    n = n / np.maximum(np.abs(n).sum(1, keepdims=True), 1e-9); low = n[:, 1:2] < 0; sign = np.where(n[:, [0, 2]] >= 0, 1., -1.)
    e = np.where(low, (1 - np.abs(n[:, [2, 0]])) * sign, n[:, [0, 2]]); return np.round((e * .5 + .5) * 65535).astype(np.uint16)


def jpeg(path, quality, mixed):
    out = io.BytesIO(); Image.open(path).convert('RGB').save(out, 'JPEG', quality=quality, subsampling=0 if mixed else 2, optimize=True); return out.getvalue()


def pack(source, name):
    d = np.load(f'{source}/{name}.npz'); p = game(d['position']); n = game(d['normal']); lo, hi = p.min(0), p.max(0); size = np.maximum(hi - lo, 1e-3)
    v = np.zeros((len(p), 10), np.uint16); v[:, :3] = np.round((p - lo) / size * 65535); v[:, 3] = np.round(d['belt'][:, 0] * 1000); v[:, 4:6] = octahedral(n)
    v[:, 6:8] = np.round(np.clip(np.c_[d['uv'][:, 0], 1 - d['uv'][:, 1]], 0, 1) * 65535); v[:, 8] = d['part']; v[:, 9] = d['flag'] + 2 * (d['side'] < 0) + 4 * (d['belt'][:, 1] > 0)
    vertices, index = np.unique(v, axis=0, return_inverse=True); order = np.unique(index.reshape(-1), return_index=True)[1]; rank = np.empty(len(vertices), int); rank[np.argsort(order)] = np.arange(len(vertices))
    vertices, index = vertices[np.argsort(order)], rank[index.reshape(-1)].astype(np.uint16 if len(vertices) < 65536 else np.uint32)
    pictures = [jpeg(f'{source}/{name}_colour.png', 90, False), jpeg(f'{source}/{name}_surface.png', 88, True), jpeg(f'{source}/{name}_mask.png', 88, True)]
    number = lambda x: round(float(x), 4); vector = lambda x: [number(q) for q in game(x)]
    parts = [dict(kind=KINDS.index(q['kind']), parent=q['parent'], pivot=vector(q['pivot']), axis=vector(q['axis']), value=number(q['value'])) for q in json.loads(str(d['parts']))]
    marks = [dict(kind=q['kind'], at=vector(q['at']), part=q['part'], aim=vector(q['aim'])) for q in json.loads(str(d['marks']))]
    head = json.dumps(dict(low=[number(x) for x in lo], size=[number(x) for x in size], radius=number(np.linalg.norm(p[:, [0, 2]], axis=1).max()), vertices=len(vertices), indices=len(index), wide=index.dtype == np.uint32,
                           pictures=[len(q) for q in pictures], parts=parts, marks=marks), separators=(',', ':')).encode(); head += b' ' * (-len(head) % 4)
    return b'RTM1' + struct.pack('<I', len(head)) + head + vertices.astype('<u2').tobytes() + index.tobytes() + b''.join(pictures), len(vertices), len(index) // 3


if __name__ == '__main__':
    source, target, *names = sys.argv[1:]; os.makedirs(target, exist_ok=True)
    for name in names or sorted(f[:-4] for f in os.listdir(source) if f.endswith('.npz')):
        data, vertices, triangles = pack(source, name); open(f'{target}/{name}.model', 'wb').write(data); print(f'{name}: {triangles} triangles, {vertices} vertices, {len(data) / 1024:.0f} KB')

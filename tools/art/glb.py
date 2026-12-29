"""Smallest possible GLB writer: named meshes from numpy arrays, no materials."""
import json, struct
import numpy as np

KINDS = {'POSITION': ('VEC3', np.float32), 'NORMAL': ('VEC3', np.float32), 'TEXCOORD_0': ('VEC2', np.float32),
         'TEXCOORD_1': ('VEC2', np.float32), 'COLOR_0': ('VEC4', np.uint8), 'JOINTS_0': ('VEC4', np.uint8), 'WEIGHTS_0': ('VEC4', np.uint8)}
TYPES = {np.float32: 5126, np.uint8: 5121, np.uint16: 5123, np.uint32: 5125}


def write(path, meshes):
    """meshes: {name: (triangles Nx3, {attribute: array})}; colours and weights as 0..1 floats"""
    blob, views, accessors, out = bytearray(), [], [], []

    def add(array, kind, target, normalized=False, limits=False):
        while len(blob) % 4:
            blob.append(0)
        views.append({'buffer': 0, 'byteOffset': len(blob), 'byteLength': array.nbytes, 'target': target})
        entry = {'bufferView': len(views) - 1, 'componentType': TYPES[array.dtype.type], 'count': len(array), 'type': kind}
        if normalized:
            entry['normalized'] = True
        if limits:
            entry['min'], entry['max'] = array.min(0).tolist(), array.max(0).tolist()
        blob.extend(array.tobytes())
        accessors.append(entry)
        return len(accessors) - 1

    for name, (triangles, attributes) in meshes.items():
        count = len(attributes['POSITION'])
        index = np.asarray(triangles).astype(np.uint16 if count < 65535 else np.uint32).reshape(-1)
        entry = {'indices': add(index, 'SCALAR', 34963), 'attributes': {}}
        for key, values in attributes.items():
            kind, dtype = KINDS[key]
            values = np.asarray(values)
            unit = dtype is np.uint8 and key != 'JOINTS_0'
            if unit:
                values = np.clip(values * 255 + .5, 0, 255)
            entry['attributes'][key] = add(np.ascontiguousarray(values.astype(dtype)), kind, 34962, unit, key == 'POSITION')
        out.append({'name': name, 'primitives': [entry]})
    while len(blob) % 4:
        blob.append(0)
    names = list(meshes)
    doc = {'asset': {'version': '2.0'}, 'buffers': [{'byteLength': len(blob)}], 'bufferViews': views, 'accessors': accessors,
           'meshes': out, 'nodes': [{'mesh': i, 'name': n} for i, n in enumerate(names)],
           'scenes': [{'nodes': list(range(len(names)))}], 'scene': 0}
    text = json.dumps(doc, separators=(',', ':')).encode()
    text += b' ' * (-len(text) % 4)
    with open(path, 'wb') as f:
        f.write(struct.pack('<4sII', b'glTF', 2, 28 + len(text) + len(blob)))
        f.write(struct.pack('<I4s', len(text), b'JSON') + text + struct.pack('<I4s', len(blob), b'BIN\0') + blob)

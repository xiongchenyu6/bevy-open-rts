"""Builds kit models: blender -b -P build.py -- <out dir> <id>...   ->  <out>/<id>.npz, <id>_colour.png, <id>_surface.png, <id>_mask.png"""
import importlib, json, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy, numpy as np

SOURCES = {'al': 'alliance', 'de': 'demon', 'ch': 'chaos', 'ne': 'neutral'}


def save(path, pixels):
    h, w = pixels.shape[:2]; im = bpy.data.images.new('x', w, h); im.colorspace_settings.name = 'Non-Color'
    rgba = np.ones((h, w, 4), np.float32); rgba[..., :3] = pixels[::-1].astype(np.float32) / 255; im.pixels.foreach_set(rgba.reshape(-1)); im.filepath_raw = path; im.file_format = 'PNG'; im.save(); bpy.data.images.remove(im)


if __name__ == '__main__':
    out, names = sys.argv[sys.argv.index('--') + 1], sys.argv[sys.argv.index('--') + 2:]; os.makedirs(out, exist_ok=True)
    for name in names:
        t = time.time(); make, size = importlib.import_module(SOURCES[name[:2]]).MODELS[name][:2]; model = make(); arrays, colour, surface = model.finish(size)
        # colour; roughness, metal, shade; team, glow. The last two are half as large.
        half = lambda a: a.astype(np.float32).reshape(size // 2, 2, size // 2, 2, -1).mean((1, 3))
        save(f'{out}/{name}_colour.png', colour[..., :3]); save(f'{out}/{name}_surface.png', half(np.dstack([surface[..., 0], surface[..., 1], surface[..., 3]]))); save(f'{out}/{name}_mask.png', half(np.dstack([colour[..., 3], surface[..., 2], colour[..., 3] * 0])))
        np.savez_compressed(f'{out}/{name}.npz', parts=json.dumps(model.parts), marks=json.dumps(model.marks), **{k: v.astype(np.float32) for k, v in arrays.items()})
        print(f'BUILT {name} in {time.time() - t:.0f} s')

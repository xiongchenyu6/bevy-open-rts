"""Puts the films of fire.py on one sheet: python fire_sheet.py <work dir> <out.jpg>

Blast: 32 frames of 256 pixels, 8 in a row. Below them dirt, puff and flame: 16 frames each of 192 pixels, 10 in a row.
All channels are stored as square roots, which keeps thin smoke smooth in 8 bits. `assets/shaders/sprites.wgsl` reads it."""
import sys

import numpy as np
from PIL import Image

source, target = sys.argv[1:]; sheet = np.zeros((2048, 2048, 3), np.float32)


def film(kind):
    f = np.load(f'{source}/{kind}.npz')['frames'].astype(np.float32); light = np.percentile(f[..., 0][f[..., 2] > .5], 99.5); heat = max(np.percentile(f[..., 1], 99.7), 1e-6)
    f[..., 0] /= light
    if kind in ('blast', 'flame'): f[..., 1] /= heat
    f = np.clip(f, 0, 1); size = f.shape[1]; y, x = np.mgrid[:size, :size] / (size - 1) * 2 - 1
    return f * np.clip((1 - np.maximum(abs(x), abs(y))) * 12, 0, 1)[None, ..., None]  # nothing reaches the border


for i, frame in enumerate(film('blast')): sheet[i // 8 * 256:, i % 8 * 256:][:256, :256] = frame
flame = film('flame'); t = np.arange(8)[:, None, None, None] / 8; flame = np.concatenate([flame[16:] * (1 - t) + flame[:8] * t, flame[8:16]])
for i, frame in enumerate(np.concatenate([film('dirt'), film('puff'), flame])): sheet[1024 + i // 10 * 192:, i % 10 * 192:][:192, :192] = frame
Image.fromarray((np.sqrt(sheet) * 255 + .5).astype(np.uint8)).save(target, quality=88, subsampling=0, optimize=True)

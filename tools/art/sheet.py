"""Draws rulers on the plan views of fit.py: sheet.py <out.jpg> <fit dir> <id>...   lines every 0.5 m, numbers in metres"""
import json, sys
import cv2, numpy as np

out, folder, names = sys.argv[1], sys.argv[2], sys.argv[3:]; rows = []
for name in names:
    info = json.load(open(f'{folder}/{name}.plan.json')); c, span = info['centre'], info['span']; row = []
    for path, (h, v, flip) in zip(info['shots'], ((0, 1, 1), (1, 2, 1), (0, 2, -1))):
        im = cv2.imread(path); n = im.shape[0]; step = .5 if span < 5 else 1.
        for axis, centre in ((0, c[h]), (1, c[v])):
            at = np.ceil((centre - span / 2) / step) * step
            while at < centre + span / 2:
                k = int(n / 2 + (at - centre) / span * n * (flip if axis == 0 else -1)); colour = (90, 90, 255) if abs(at) < 1e-6 else (200, 200, 120)
                cv2.line(im, (k, 0) if axis == 0 else (0, k), (k, n) if axis == 0 else (n, k), colour, 1)
                cv2.putText(im, f'{at:g}', (k + 2, n - 5) if axis == 0 else (2, k - 2), cv2.FONT_HERSHEY_SIMPLEX, .42, (255, 255, 255), 1, cv2.LINE_AA); at += step
        row.append(im)
    row = np.hstack(row); cv2.putText(row, f'{name}: top, side, front', (8, 18), cv2.FONT_HERSHEY_SIMPLEX, .55, (80, 255, 255), 1, cv2.LINE_AA); rows.append(row)
cv2.imwrite(out, np.vstack(rows), [cv2.IMWRITE_JPEG_QUALITY, 85])

"""Ground layers of the four biomes from Poly Haven scans (CC0) -> assets/terrain/<biome>/<n>_colour.jpg, <n>_relief.jpg

usage: ground_textures.py <scans dir> <out dir> [sheet.jpg]     scans dir holds <id>/{diff,nor,disp}.* in 1k
Colour is moved towards the biome's palette (mean and spread in Lab), relief = normal x, normal y, height.
"""
import glob, os, sys
import cv2, numpy as np

SIZE = 512
# layers: open ground, patches, tracks, scree, cliff.  id, target mean colour (sRGB), how far to move, contrast[, how much
# darker than the mean and how much lighter a spot may be]
BIOMES = {
    'desert': [('gravelly_sand', '#a97a50', .8, 1.05), ('dry_ground_rocks', '#b58a60', .8, 1.0), ('grass_path_3', '#866348', .85, 1.0),
               ('rocky_trail', '#9a7152', .8, 1.05), ('cliff_side', '#92694c', .92, 1.05)],
    'highland': [('leafy_grass', '#535f34', .9, .95), ('rocky_terrain_02', '#56623a', .8, 1.0), ('dirt', '#74604a', .8, 1.05),
                 ('aerial_rocks_01', '#77725f', .75, 1.0), ('rock_face_03', '#7f7768', .8, 1.05)],
    'snow': [('snow_field_aerial', '#c9d3de', .85, .9), ('snow_03', '#b3b9c0', .8, .75), ('rocks_ground_04', '#7f7f80', .8, 1.0),
             ('rocks_ground_05', '#85888f', .8, 1.0), ('rock_08', '#6b717c', .85, 1.1)],
    'ash': [('burned_ground_01', '#474240', .85, .6, 14, 12), ('coast_sand_05', '#38363a', .8, 1.0), ('rock_ground_02', '#66605a', .8, 1.0),
            ('gray_rocks', '#4b484a', .8, 1.0), ('dark_rock', '#37343a', .8, 1.1)],
}


def read(scans, name, kind, flag):
    path = glob.glob(f'{scans}/{name}/{kind}.*')[0]
    image = cv2.imread(path, flag)
    if image.dtype == np.uint16:
        image = (image / 257).astype(np.uint8)
    return cv2.resize(image, (SIZE, SIZE), interpolation=cv2.INTER_AREA)


def palette(image, colour, amount, contrast, dark=99, light=99):
    lab = cv2.cvtColor(image.astype(np.float32) / 255, cv2.COLOR_BGR2LAB)
    r, g, b = (int(colour[i:i + 2], 16) / 255 for i in (1, 3, 5))
    want = cv2.cvtColor(np.float32([[[b, g, r]]]), cv2.COLOR_BGR2LAB)[0, 0]
    mean = lab.reshape(-1, 3).mean(0)
    # large blotches repeat visibly: flatten them
    size = SIZE // 3 | 1
    wide = np.pad(lab, ((size, size), (size, size), (0, 0)), 'wrap')
    low = cv2.GaussianBlur(wide, (0, 0), SIZE / 7)[size:-size, size:-size]
    lab = lab - (low - mean) * .75
    # the hue follows further than the light, so that nothing stays gaudy
    lab = (lab - mean) * [contrast, .8, .8] + mean + (want - mean) * amount
    level = lab[..., 0].mean()
    lab[..., 0] = np.clip(lab[..., 0], level - dark, level + light)
    return np.clip(cv2.cvtColor(lab.astype(np.float32), cv2.COLOR_LAB2BGR) * 255, 0, 255).astype(np.uint8)


scans, out = sys.argv[1:3]
rows = []
for biome, layers in BIOMES.items():
    os.makedirs(f'{out}/{biome}', exist_ok=True)
    row = []
    for i, (name, *look) in enumerate(layers):
        picture = palette(read(scans, name, 'diff', cv2.IMREAD_COLOR), *look)
        normal = read(scans, name, 'nor', cv2.IMREAD_COLOR)
        height = read(scans, name, 'disp', cv2.IMREAD_GRAYSCALE).astype(np.float32)
        low, high = np.percentile(height, (1, 99))
        height = np.clip((height - low) / max(high - low, 1) * 255, 0, 255).astype(np.uint8)
        relief = np.dstack([height, normal[..., 1], normal[..., 2]])  # BGR order on disk: height, y, x
        cv2.imwrite(f'{out}/{biome}/{i}_colour.jpg', picture, [cv2.IMWRITE_JPEG_QUALITY, 86])
        cv2.imwrite(f'{out}/{biome}/{i}_relief.jpg', relief, [cv2.IMWRITE_JPEG_QUALITY, 88])
        row.append(np.tile(cv2.resize(picture, (200, 200), interpolation=cv2.INTER_AREA), (2, 2, 1)))
    rows.append(np.hstack(row))
if len(sys.argv) > 3:
    cv2.imwrite(sys.argv[3], np.vstack(rows), [cv2.IMWRITE_JPEG_QUALITY, 85])

# Pictures, models and sounds

Everything here is either made by the scripts in `tools/`, or comes from sources that anybody may use. The scripts need
Blender 5.2 and Python with numpy, Pillow and OpenCV; each says at its head how it is called.

## Units, buildings and things (`assets/units/*.model`)

| | |
| --- | --- |
| `al_*`, `de_*`, `ch_*`, `ne_*` | modelled by code: `alliance.py`, `demon.py`, `chaos.py`, `neutral.py`, on the modelling kit `kit.py`, which also paints the surfaces. No outside material |
| the seven soldiers `*_rifle`, `*_rocket`, `de_flame` | `soldiers.py`. Bodies: pictures by FLUX.2 klein 4B (Apache-2.0) from the prompts in `tools/art/soldier_bodies.txt`, turned into models by TRELLIS.2 (MIT). Weapons: `weapons.py`. Movements: animation library of [Mesh2Motion](https://github.com/scottpetrovic/mesh2motion-app) (its material is CC0) |

```sh
blender -b -P tools/art/build.py -- <built> al_tank de_hq …      # model, paint, surface, mask
python tools/art/pack.py <built> assets/units                    # all of them -> .model
```

`tools/art/view.py` shows a built model as the game's camera sees it. `tools/art/motion.py` moves its parts by the same
rules as `assets/shaders/figure.wgsl`.

## Battlefields (`assets/terrain/`)

All outside material is CC0 from [Poly Haven](https://polyhaven.com).

| | |
| --- | --- |
| `{desert,highland,snow,ash}/{0..4}_{colour,relief}.jpg` | five layers of ground for each land, by `ground_textures.py` from gravelly_sand, dry_ground_rocks, grass_path_3, rocky_trail, cliff_side; leafy_grass, rocky_terrain_02, dirt, aerial_rocks_01, rock_face_03; snow_field_aerial, snow_03, rocks_ground_04, rocks_ground_05, rock_08; burned_ground_01, coast_sand_05, rock_ground_02, gray_rocks, dark_rock |
| `rocks.glb` | ten boulders, by `rocks.py` from namaqualand_boulder_02 to 06, boulder_01, rock_07, rock_09, rock_moss_set_01 |
| `cliffs.glb` | eight pieces of rock wall, by `cliffs.py` from namaqualand_cliff_01, namaqualand_cliff_02, rock_face_01, rock_face_02 |
| `flora.glb`, `flora.png` | trees, shrubs and grass, drawn and modelled by `flora.py`. No outside material |

## Effects (`assets/effects/films.jpg`)

Blasts, thrown dirt, flames and smoke, simulated with Blender's gas solver (`fire.py`) and put on one sheet
(`fire_sheet.py`). No outside material.

## Interface

| | |
| --- | --- |
| `ui/glyphs.png` | all signs, drawn by `glyphs.py` |
| `ui/cursors.png` | the pointers, drawn by `cursors.py` |
| `web/icons/*.png` | the icon of the game, the tank of the Alliance, by `icons.py` |
| `ui/cameos.jpg` | portraits of all units and buildings, rendered from the game's own models by `cameos.py`; `montage` puts them on the sheet in the order of `cameos.txt` |
| `ui/maps.jpg` | all maps from straight above, taken from the running game by `shot above <dir> 1024`; `montage -tile 4x -geometry 512x512+0+0` puts them on the sheet in the order of their numbers |
| `ui/title.jpg`, `campaign/mission_*.jpg` | the picture behind the menus and those of the missions, by `scenes.py`: the game's own models, ground, rocks, plants and fire under photographed skies of Poly Haven (CC0): belfast_sunset, sunflowers, qwantani_dusk_2, overcast_soil, rustig_koppie and industrial_sunset, all "puresky" |
| `fonts/BarlowCondensed-*.ttf` | [Barlow](https://github.com/jpt/barlow) by Jeremy Tribby, SIL Open Font License 1.1 |
| `fonts/wqy-microhei-ui.ttf` | the Chinese signs that the game uses, cut out of WenQuanYi Micro Hei (Apache-2.0 or GPL-3 with font exception) by `scripts/subset_font.sh`; see `fonts/WQY-LICENSE-PROVENANCE.md` |
| `names/wqy-microhei-names.ttf` | the common signs of the same font, for the names of players |

## Sounds, music and voices (`assets/sfx`, `assets/music`, `assets/voice`)

Made by the scripts in `tools/audio/`; its [README](tools/audio/README.md) says how, and
[`sources.csv`](tools/audio/sources.csv) names author, licence and address of every single recording.

| | |
| --- | --- |
| `sfx/*` | recordings from Freesound and OpenGameArt, all CC0 1.0, and synthetic tones and noise |
| `music/*` | six pieces by [Scott Buckley](https://www.scottbuckley.com.au), shortened, CC-BY 4.0. The credits of the game name them: that is a condition of the licence |
| `voice/*` | spoken by the speech model Kokoro-82M (Apache-2.0). The voices are not those of real people |

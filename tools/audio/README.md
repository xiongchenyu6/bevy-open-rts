# Sounds, music and voices

Everything in `assets/sfx`, `assets/music` and `assets/voice` is made by these scripts from recordings, and from tones and
noise where nature has no model. `src/sound/catalogue.rs` says which files the game asks for.

## Rebuild

It needs Python 3.14, `ffmpeg` and `7z`, takes about 2 GB of downloads and a quarter of an hour.

```sh
pip install -r tools/audio/requirements.txt
cd tools/audio
python fetch.py raw                                   # the recordings that sources.csv names
for group in weapons impacts machines work powers interface weather; do python $group.py raw ../../assets/sfx; done
python music.py raw ../../assets/music
python voice.py raw ../../assets/voice
python check.py ../../assets                          # loudness, peaks, start, seams of every file
```

A script takes names as well and then makes only these: `python weapons.py raw ../../assets/sfx shell bullet`.

| Script | Makes |
| --- | --- |
| `weapons.py` | guns, rockets, rays, flame, drill |
| `impacts.py` | hits, explosions, collapsing walls, wrecks, falling soldiers, water |
| `machines.py` | engines as loops, steps |
| `work.py` | building, repairing, mining, doors, power, crates |
| `powers.py` | superweapons and support |
| `interface.py` | the console of the commander |
| `weather.py` | the places as stereo loops, thunder |
| `music.py` | passages of finished pieces |
| `voice.py` | all spoken lines, and how each side sounds |
| `dsp.py`, `kit.py` | filters, envelopes, loudness; what several groups share |
| `look.py` | spectrograms and numbers of files, for judging without ears |
| `hear.py` | a speech recogniser reads the lines back: can they be understood? |

## Levels

Loudest 400 ms (EBU R 128, momentary): what happens in the world −14 LUFS, loops and the interface −20, voices −17; music −18
over the whole piece. No peak above −1 dBFS. So the game needs one gain per sound only for how near or important it is.

## Sources

Every single file with title, author, licence, page and download address is in [`sources.csv`](sources.csv): 176 recordings by
81 people of [Freesound](https://freesound.org), all CC0 1.0, taken from the [FSD50K](https://huggingface.co/datasets/Fhrozen/FSD50k)
collection, and files of these packs of [OpenGameArt](https://opengameart.org), taken from a
[mirror](https://huggingface.co/datasets/nyuuzyou/OpenGameArt-CC0):

| Pack | Author | Licence | Files |
| --- | --- | --- | --- |
| [100 CC0 metal and wood SFX](https://opengameart.org/content/100-cc0-metal-and-wood-sfx) | rubberduck | CC0 1.0 | 4 |
| [16 button clicks](https://opengameart.org/content/16-button-clicks) | Independent.nu | CC0 1.0 | 7 |
| [33 metal clang sounds from cast iron pans](https://opengameart.org/content/33-metal-clang-sounds-cast-iron-pans) | bart | CC0 1.0 | 5 |
| [40 CC0 water / splash / slime SFX](https://opengameart.org/content/40-cc0-water-splash-slime-sfx) | rubberduck | CC0 1.0 | 6 |
| [75 CC0 breaking / falling / hit sfx](https://opengameart.org/content/75-cc0-breaking-falling-hit-sfx) | rubberduck | CC0 1.0 | 15 |
| [Click & Car Blinker](https://opengameart.org/content/click-car-blinker) | Freesound users: j1987, morgantj, miastodzwiekow | CC0 1.0 | 6 |
| [Electricity Sound Effects](https://opengameart.org/content/electricity-sound-effects-0) | BMacZero | CC0 1.0 | 2 |
| [SFX - Circuit breaker](https://opengameart.org/content/sfx-circuit-breaker) | CleytonKauffman | CC0 1.0 | 2 |

Music. The pieces are shortened, and the licence wants that said. The credits of the game must name them like this, with the word
"shortened":

| Piece | Credit | |
| --- | --- | --- |
| `battle_1` | Goliath by Scott Buckley – released under CC-BY 4.0. www.scottbuckley.com.au | [page](https://www.scottbuckley.com.au/library/goliath/) |
| `calm_2` | Intervention by Scott Buckley – released under CC-BY 4.0. www.scottbuckley.com.au | [page](https://www.scottbuckley.com.au/library/intervention/) |
| `menu` | Juggernaut by Scott Buckley – released under CC-BY 4.0. www.scottbuckley.com.au | [page](https://www.scottbuckley.com.au/library/juggernaut/) |
| `calm_1` | Machina by Scott Buckley – released under CC-BY 4.0. www.scottbuckley.com.au | [page](https://www.scottbuckley.com.au/library/machina/) |
| `battle_2` | Red (No Vocals Alternative Mix) by Scott Buckley – released under CC-BY 4.0. www.scottbuckley.com.au | [page](https://www.scottbuckley.com.au/library/red/) |
| `victory`, `defeat` | Monomyth – The Fall by Scott Buckley – released under CC-BY 4.0. www.scottbuckley.com.au | [page](https://www.scottbuckley.com.au/library/the-fall/) |

Voices: spoken by [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) (version 1.0 for English, 1.1-zh for Chinese), a speech
model under Apache-2.0, on the processor. Nobody real is imitated.

## Spoken lines

| Announcer | English | Chinese |
| --- | --- | --- |
| `battle_begins` | Commander, the field is yours. | 指挥官，战场交给你了。 |
| `construction_complete` | Building operational. | 新建筑已启用。 |
| `unit_ready` | New unit standing by. | 新部队已就位。 |
| `training` | Order in production. | 开始生产。 |
| `not_enough_ore` | We need more ore. | 矿石不够了。 |
| `not_enough_crystal` | We need more crystal. | 水晶不够了。 |
| `low_power` | Power is running low. | 电力不足。 |
| `power_restored` | Power restored. | 供电已恢复。 |
| `base_under_attack` | Our base is taking fire. | 基地遭到攻击！ |
| `unit_under_attack` | Our troops are in contact. | 前线部队正在交火。 |
| `miners_under_attack` | Our miners are under fire. | 采矿车遭到攻击！ |
| `ally_under_attack` | An ally is calling for help. | 盟友请求支援。 |
| `unit_lost` | We lost a unit. | 我们损失了一个单位。 |
| `building_lost` | We lost a building. | 一座建筑被摧毁。 |
| `building_captured` | The building is ours. | 建筑已被我们占领。 |
| `unit_promoted` | A crew has been promoted. | 有部队获得晋升。 |
| `crate_found` | Supplies recovered. | 补给已到手。 |
| `power_available` | Support is on call. | 支援已准备就绪。 |
| `superweapon_ready` | Our superweapon is armed. | 我们的超级武器可以发射了。 |
| `enemy_superweapon_ready` | Warning. Enemy superweapon is armed. | 警告，敌方超级武器已就绪。 |
| `enemy_superweapon_launched` | Warning! Enemy superweapon launched! | 警告！敌方超级武器已发射！ |
| `enemy_power_used` | The enemy has called in support. | 敌人呼叫了支援。 |
| `new_objective` | New orders received. | 收到新的任务。 |
| `player_defeated` | A commander has been defeated. | 一名指挥官已被击败。 |
| `player_left` | A commander has left the field. | 一名指挥官离开了战场。 |
| `enemy_surrenders` | The enemy surrenders. | 敌人投降了。 |
| `enemy_headquarters_lost` | Enemy command center destroyed. | 敌方指挥中心已被摧毁。 |
| `cannot_build_here` | We cannot build here. | 这里不能建造。 |
| `ore_exhausted` | This ore field is exhausted. | 这片矿区已经采空。 |
| `victory` | Victory. The field is ours. | 胜利！战场属于我们。 |
| `defeat` | We are defeated. All forces, withdraw. | 我们战败了，全体撤退。 |

| Side | Line | English | Chinese |
| --- | --- | --- | --- |
| Alliance | `select_1` | Send it, command. | 请指挥部指示。 |
| Alliance | `select_2` | Reading you clear. | 信号清晰。 |
| Alliance | `select_3` | On station. | 原地待命。 |
| Alliance | `move_1` | Copy, moving out. | 收到，马上出发。 |
| Alliance | `move_2` | New route confirmed. | 路线确认。 |
| Alliance | `move_3` | On our way. | 正在前往。 |
| Alliance | `attack_1` | Target marked. Firing. | 目标锁定，开火！ |
| Alliance | `attack_2` | Weapons free! | 自由射击！ |
| Alliance | `build_1` | Work crew is on it. | 工程组，马上开工。 |
| Demon | `select_1` | Who do we burn? | 这回烧谁？ |
| Demon | `select_2` | Ha! Who is next? | 哈哈，快说！ |
| Demon | `select_3` | The furnace is hungry! | 火烧得正旺！ |
| Demon | `move_1` | Crush the road! | 碾过去！ |
| Demon | `move_2` | Get out of my way! | 都给我让开！ |
| Demon | `move_3` | Full steam ahead! | 油门踩到底！ |
| Demon | `attack_1` | Smash them flat! | 把他们砸扁！ |
| Demon | `attack_2` | Burn it all down! | 全部烧光！ |
| Demon | `build_1` | Hammer it down! | 开炉，动工！ |
| Chaos | `select_1` | We are listening. | 我们在听。 |
| Chaos | `select_2` | All of us hear you. | 我们，不止一个。 |
| Chaos | `select_3` | Speak to us. | 对我们说吧。 |
| Chaos | `move_1` | We drift there. | 我们飘过去。 |
| Chaos | `move_2` | The path knows us. | 这条路认得我们。 |
| Chaos | `move_3` | We follow the pull. | 我们随它而去。 |
| Chaos | `attack_1` | They will be silent. | 他们会安静下来。 |
| Chaos | `attack_2` | Let them dissolve. | 让他们消散。 |
| Chaos | `build_1` | It wants to grow. | 它想要生长。 |

"""The spoken lines: announcer and units of three factions, English and Chinese.

    python voice.py <raw folder> <assets folder> [part of a path ...]

Speech comes from the open model Kokoro-82M (Apache-2.0) on the processor; every faction then gets its own sound.
"""
import sys
from pathlib import Path

import numpy as np

import dsp
from dsp import RATE, band, bell, count, db, high, low, noise, shelf

# --- the lines ------------------------------------------------------------------------------------

ANNOUNCER = {
    "battle_begins": ("Commander, the field is yours.", "指挥官，战场交给你了。"),
    "construction_complete": ("Building operational.", "新建筑已启用。"),
    "unit_ready": ("New unit standing by.", "新部队已就位。"),
    "training": ("Order in production.", "开始生产。"),
    "not_enough_ore": ("We need more ore.", "矿石不够了。"),
    "not_enough_crystal": ("We need more crystal.", "水晶不够了。"),
    "low_power": ("Power is running low.", "电力不足。"),
    "power_restored": ("Power restored.", "供电已恢复。"),
    "base_under_attack": ("Our base is taking fire.", "基地遭到攻击！"),
    "unit_under_attack": ("Our troops are in contact.", "前线部队正在交火。"),
    "miners_under_attack": ("Our miners are under fire.", "采矿车遭到攻击！"),
    "ally_under_attack": ("An ally is calling for help.", "盟友请求支援。"),
    "unit_lost": ("We lost a unit.", "我们损失了一个单位。"),
    "building_lost": ("We lost a building.", "一座建筑被摧毁。"),
    "building_captured": ("The building is ours.", "建筑已被我们占领。"),
    "unit_promoted": ("A crew has been promoted.", "有部队获得晋升。"),
    "crate_found": ("Supplies recovered.", "补给已到手。"),
    "power_available": ("Support is on call.", "支援已准备就绪。"),
    "superweapon_ready": ("Our superweapon is armed.", "我们的超级武器可以发射了。"),
    "enemy_superweapon_ready": ("Warning. Enemy superweapon is armed.", "警告，敌方超级武器已就绪。"),
    "enemy_superweapon_launched": ("Warning! Enemy superweapon launched!", "警告！敌方超级武器已发射！"),
    "enemy_power_used": ("The enemy has called in support.", "敌人呼叫了支援。"),
    "new_objective": ("New orders received.", "收到新的任务。"),
    "player_defeated": ("A commander has been defeated.", "一名指挥官已被击败。"),
    "player_left": ("A commander has left the field.", "一名指挥官离开了战场。"),
    "enemy_surrenders": ("The enemy surrenders.", "敌人投降了。"),
    "enemy_headquarters_lost": ("Enemy command center destroyed.", "敌方指挥中心已被摧毁。"),
    "cannot_build_here": ("We cannot build here.", "这里不能建造。"),
    "ore_exhausted": ("This ore field is exhausted.", "这片矿区已经采空。"),
    "victory": ("Victory. The field is ours.", "胜利！战场属于我们。"),
    "defeat": ("We are defeated. All forces, withdraw.", "我们战败了，全体撤退。"),
}

UNITS = {
    # Disciplined radio talk.
    "alliance": {
        "select_1": ("Send it, command.", "请指挥部指示。"),
        "select_2": ("Reading you clear.", "信号清晰。"),
        "select_3": ("On station.", "原地待命。"),
        "move_1": ("Copy, moving out.", "收到，马上出发。"),
        "move_2": ("New route confirmed.", "路线确认。"),
        "move_3": ("On our way.", "正在前往。"),
        "attack_1": ("Target marked. Firing.", "目标锁定，开火！"),
        "attack_2": ("Weapons free!", "自由射击！"),
        "build_1": ("Work crew is on it.", "工程组，马上开工。"),
    },
    # Brutal, and it is great fun.
    "demon": {
        "select_1": ("Who do we burn?", "这回烧谁？"),
        "select_2": ("Ha! Who is next?", "哈哈，快说！"),
        "select_3": ("The furnace is hungry!", "火烧得正旺！"),
        "move_1": ("Crush the road!", "碾过去！"),
        "move_2": ("Get out of my way!", "都给我让开！"),
        "move_3": ("Full steam ahead!", "油门踩到底！"),
        "attack_1": ("Smash them flat!", "把他们砸扁！"),
        "attack_2": ("Burn it all down!", "全部烧光！"),
        "build_1": ("Hammer it down!", "开炉，动工！"),
    },
    # Calm, many, not quite human.
    "chaos": {
        "select_1": ("We are listening.", "我们在听。"),
        "select_2": ("All of us hear you.", "我们，不止一个。"),
        "select_3": ("Speak to us.", "对我们说吧。"),
        "move_1": ("We drift there.", "我们飘过去。"),
        "move_2": ("The path knows us.", "这条路认得我们。"),
        "move_3": ("We follow the pull.", "我们随它而去。"),
        "attack_1": ("They will be silent.", "他们会安静下来。"),
        "attack_2": ("Let them dissolve.", "让他们消散。"),
        "build_1": ("It wants to grow.", "它想要生长。"),
    },
}

# Voices of the model, mixed, and the pace.
VOICES = {
    ("english", "announcer"): ({"af_heart": 0.55, "bf_emma": 0.45}, 1.08),
    ("english", "alliance"): ({"am_michael": 0.7, "am_fenrir": 0.3}, 1.15),
    ("english", "demon"): ({"am_fenrir": 0.6, "am_puck": 0.4}, 1.15),
    ("english", "chaos"): ({"bf_lily": 1.0}, 1.05),
    ("chinese", "announcer"): ({"zf_099": 1.0}, 1.05),
    ("chinese", "alliance"): ({"zm_009": 1.0}, 1.15),
    ("chinese", "demon"): ({"zm_058": 1.0}, 1.10),
    ("chinese", "chaos"): ({"zf_094": 1.0}, 1.05),
}


def script():
    """All lines: (language, speaker, name, text)."""
    for i, language in enumerate(("english", "chinese")):
        for name, texts in ANNOUNCER.items():
            yield language, "announcer", name, texts[i]
        for faction, lines in UNITS.items():
            for name, texts in lines.items():
                yield language, faction, name, texts[i]


def file_of(language, speaker, name):
    return f"{language}/announcer/{name}.ogg" if speaker == "announcer" else f"{language}/units/{speaker}/{name}.ogg"


# --- speaking -------------------------------------------------------------------------------------

class Speaker:
    def __init__(self, folder):
        self.folder, self.models = Path(folder), {}

    def model(self, language):
        if language not in self.models:
            from kokoro_onnx import Kokoro
            if language == "english":
                self.models[language] = Kokoro(str(self.folder / "kokoro-v1.0.onnx"), str(self.folder / "voices-v1.0.bin"))
            else:
                from misaki import zh
                self.models[language] = Kokoro(str(self.folder / "kokoro-v1.1-zh.onnx"), str(self.folder / "voices-v1.1-zh.bin"),
                                               vocab_config=str(self.folder / "config-v1.1-zh.json"))
                self.phonemes = zh.ZHG2P(version="1.1")
        return self.models[language]

    def say(self, text, language, voices, pace):
        model = self.model(language)
        style = sum(model.get_voice_style(v) * w for v, w in voices.items()).astype(np.float32)
        if language == "english":
            x, rate = model.create(text, voice=style, speed=pace, lang="en-us")
        else:
            x, rate = model.create(self.phonemes(text)[0], voice=style, speed=pace, is_phonemes=True)
        x = dsp.resample(np.asarray(x, dtype=float), rate, RATE)
        return trim(x)


def trim(x, below=-38.0):
    """Without the silence in front and behind."""
    e = dsp.follow(x, 0.002, 0.015)
    loud = np.where(e > e.max() * db(below))[0]
    return dsp.ends(x[max(0, loud[0] - count(0.008)):loud[-1] + count(0.05)], 0.003, 0.03)


# --- the sound of each side -----------------------------------------------------------------------

def act(x, melody=1.0, semitones=0.0, throat=0.0, whisper=False):
    """The same sentence, played differently. Returns it and its pitch (Hz per sample).

    `melody` widens (above 1) or flattens the rise and fall of the voice, `semitones` moves its pitch, `throat` the
    resonances of the mouth, so that a small speaker becomes a large one.
    """
    import pyworld
    x = np.ascontiguousarray(x, dtype=float)
    hz, at = pyworld.harvest(x, RATE, f0_floor=60.0, f0_ceil=500.0)
    hz = pyworld.stonemask(x, hz, at, RATE)
    mouth, air = pyworld.cheaptrick(x, hz, at, RATE), pyworld.d4c(x, hz, at, RATE)
    voiced = hz > 0
    middle = np.exp(np.log(hz[voiced]).mean())
    hz[voiced] = middle * (hz[voiced] / middle) ** melody * 2 ** (semitones / 12)
    if throat:
        bins = np.arange(mouth.shape[1])
        source = bins / 2 ** (throat / 12)
        mouth = np.exp([np.interp(source, bins, row) for row in np.log(mouth)])
        air = np.array([np.interp(source, bins, row) for row in air])
    y = pyworld.synthesize(hz * (not whisper), np.ascontiguousarray(mouth), np.ascontiguousarray(air), RATE)
    line = np.interp(np.arange(len(x)) / RATE, at[voiced], hz[voiced])
    return dsp.fit(y, len(x) / RATE), line


def even(x):
    """Every syllable about as loud as the others."""
    return dsp.squeeze(dsp.squeeze(high(x, 75), -20, 3.0, 0.004, 0.09), -9, 4.0, 0.001, 0.04)


def announcer(x, seed):
    x = bell(bell(even(x), 260, -1.5, 0.8), 3100, 2.5, 0.8)
    x = shelf(x, 9000, 1.5)
    return dsp.room(x, seed, 0.14, -25.0, 5000)


def alliance(x, seed):
    """A light radio band, opened and closed by the squelch."""
    x = dsp.unit(even(x))
    x = high(low(x, 4700, 4), 330, 4)
    x = dsp.drive(dsp.unit(bell(x, 1900, 3.0, 0.9)), 7.0)
    x = low(high(x, 300, 2), 5300, 4)
    hiss = band(noise(len(x) / RATE + 0.13, seed), 700, 4000)
    hiss = hiss / np.sqrt((hiss ** 2).mean())
    t = np.arange(len(hiss)) / RATE
    end = len(x) / RATE
    # The channel opens with a tick, hisses quietly under the voice and closes with a short burst.
    bed = np.full(len(hiss), db(-42.0))
    bed += db(-21.0) * np.exp(-t / 0.007)
    tail = t - (end + 0.012)
    bed += np.where(tail > 0, db(-23.0) * np.minimum(1, np.maximum(0, tail) / 0.002) * np.exp(-np.maximum(tail, 0) / 0.022), 0)
    bed[t > end + 0.11] = 0
    y = dsp.fit(dsp.unit(x), len(hiss) / RATE) + hiss * bed
    click = dsp.ring(np.eye(1, count(0.012))[0], [1650, 2700], [0.012, 0.008], [0, -4])
    y[:len(click)] += dsp.unit(click) * db(-15)
    return y


def demon(x, seed):
    """A big throat behind iron: it plays its lines wide and deep, rattles like an engine, and an amplifier tears it."""
    x = even(x)
    big, hz = act(x, 1.3, -3.6, -2.0)
    under, _ = act(x, 1.3, -10.6, -3.5)
    # False vocal folds: every second beat of the voice is weaker, and never quite regular.
    seconds = len(x) / RATE
    rattle = 0.5 + 0.5 * np.sin(dsp.phase(hz / 2) + 0.9 * dsp.drift(seconds, seed, 25))
    y = dsp.unit(big * (0.55 + 0.45 * rattle)) + dsp.unit(low(under, 900)) * db(-7)
    torn = dsp.drive(high(dsp.unit(y), 140), 11.0, bias=0.25)
    plate = dsp.ring(high(y, 250) * 0.02, [212, 347, 561, 893, 1420, 2130], [0.10, 0.09, 0.075, 0.06, 0.05, 0.04], [0, -1, -2, -3, -5, -7])
    y = dsp.unit(low(y, 3000)) * db(-2) + dsp.unit(low(torn, 6500)) * db(-1) + dsp.unit(plate) * db(-13)
    # The consonants come from the speaker as he is, or nobody would understand a word.
    y = dsp.unit(bell(bell(y, 170, 2.0, 0.8), 2500, 4.0, 0.8)) + dsp.unit(high(x, 2600)) * db(-8)
    return dsp.room(high(y, 80), seed, 0.14, -20.0, 3500)


def chaos(x, seed):
    """Many mouths, one sentence: hardly any melody, whispers that run along, in a wide dark place."""
    x = even(x)
    wave = dsp.drift(len(x) / RATE, seed, 3.0) * 0.0009
    t = np.arange(len(x)) / RATE

    def moved(y, cents, late, depth):
        y = np.interp(np.arange(int(len(y) / 2 ** (cents / 1200))) * 2 ** (cents / 1200), np.arange(len(y)), y)
        y = dsp.fit(y, len(x) / RATE)
        return np.interp(t - late - depth * wave, t, y, left=0, right=0)

    one = dsp.unit(act(x, 0.55)[0])
    below = dsp.unit(act(x, 0.4, -5.0, -1.5)[0])
    above = dsp.unit(act(x, 0.3, 7.0, 1.0)[0])
    breath = dsp.unit(high(act(x, whisper=True)[0], 600))
    choir = one + moved(one, 14, 0.013, 1) * db(-3) + moved(one, -17, 0.021, -1) * db(-4)
    choir += moved(below, 5, 0.008, 1) * db(-6) + moved(above, -8, 0.017, -1) * db(-15) + moved(breath, 0, 0.004, 1) * db(-8)
    n = count(0.9)
    r = dsp.dice(seed + 2)
    s = np.arange(n) / RATE
    hall = sum(band(r.standard_normal(n), a, b) * np.exp(-6.9 * s / d) for a, b, d in ((180, 700, 0.9), (700, 2500, 0.75), (2500, 6000, 0.4)))
    hall *= np.minimum(1, s / 0.03)
    from scipy.signal import fftconvolve
    y = np.concatenate([dsp.unit(choir), np.zeros(count(0.45))])
    wet = fftconvolve(high(y, 200), hall)[:len(y)]
    y = y + wet / np.abs(wet).max() * db(-11)
    y[-count(0.25):] *= np.linspace(1, 0, count(0.25)) ** 1.5
    return bell(high(y, 110), 2700, 2.0, 0.9)


SOUND = {"announcer": announcer, "alliance": alliance, "demon": demon, "chaos": chaos}


def main():
    raw, out, only = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:]
    speaker = Speaker(raw / "kokoro")
    for i, (language, who, name, text) in enumerate(script()):
        file = file_of(language, who, name)
        if only and not any(o in file for o in only):
            continue
        x = speaker.say(text, language, *VOICES[language, who])
        x = SOUND[who](x, 100 + i)
        x = dsp.level(dsp.ends(dsp.from_onset(x, -36), 0.001, 0.03), -17.0, -1.5)
        dsp.save(out / file, x, 3.0)


if __name__ == "__main__":
    main()

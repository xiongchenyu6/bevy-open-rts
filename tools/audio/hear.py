"""Checks with an open speech recogniser (Whisper) that the lines can be understood: hear.py <raw> <assets/voice> [-raw] [part ...]"""
import difflib
import re
import sys
from pathlib import Path

import numpy as np

import dsp
import voice


def plain(text, language):
    if language == "english":
        return re.sub(r"[^a-z ]", "", text.lower().replace("-", " ")).split()
    from pypinyin import lazy_pinyin
    return lazy_pinyin(re.sub(r"[^\u4e00-\u9fff]", "", text))


def alike(a, b):
    return difflib.SequenceMatcher(None, a, b).ratio()


def main():
    from faster_whisper import WhisperModel
    raw, out, rest = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:]
    model = WhisperModel("small", device="cpu", compute_type="int8", cpu_threads=8)
    total = []
    for language, who, name, text in voice.script():
        file = voice.file_of(language, who, name)
        if rest and not any(o in file for o in rest):
            continue
        x = dsp.resample(np.concatenate([np.zeros(9600), dsp.load(out / file), np.zeros(19200)]), 48000, 16000).astype(np.float32)
        parts, _ = model.transcribe(x, language={"english": "en", "chinese": "zh"}[language], beam_size=5, condition_on_previous_text=False)
        parts = list(parts)
        heard = " ".join(p.text.strip() for p in parts)
        score = alike(plain(text, language), plain(heard, language))
        total.append(score)
        print(f"{score:.2f} {len(dsp.load(out / file)) / dsp.RATE:.2f}s {file} | {text} | {heard}", flush=True)
    print(f"{len(total)} lines, {np.mean(total):.3f} on average, {sum(s >= 0.99 for s in total)} exact")


if __name__ == "__main__":
    main()

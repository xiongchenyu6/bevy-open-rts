"""Toolbox of the sound scripts: load, filter, shape, layer, measure, write.

Sounds are float arrays at 48 kHz: shape (n,) for mono, (n, 2) for stereo. Gains are decibels, times seconds.
"""
import subprocess
from pathlib import Path

import numpy as np
import soundfile as sf
from scipy import signal
from scipy.ndimage import maximum_filter1d, minimum_filter1d, uniform_filter1d

RATE = 48000


# --- small things ---------------------------------------------------------------------------------

def db(gain):
    return 10.0 ** (np.asarray(gain, dtype=float) / 20.0)


def count(seconds):
    return int(round(seconds * RATE))


def times(x):
    return np.arange(len(x)) / RATE


def dice(seed):
    return np.random.default_rng(seed)


# --- files ----------------------------------------------------------------------------------------

def load(path, start=0.0, end=None, speed=1.0, stereo=False):
    """A recording, or the part from `start` to `end`. `speed` 0.5 plays it at half speed, an octave lower."""
    try:
        with sf.SoundFile(str(path)) as f:
            f.seek(int(start * f.samplerate))
            frames = -1 if end is None else int((end - start) * f.samplerate)
            x, rate = f.read(frames, dtype="float64", always_2d=True), f.samplerate
    except sf.LibsndfileError:
        cut = ["-ss", str(start)] + ([] if end is None else ["-to", str(end)])
        raw = subprocess.run(
            ["ffmpeg", "-v", "error", *cut, "-i", str(path), "-ac", "2", "-ar", str(RATE), "-f", "f32le", "-"],
            check=True, capture_output=True).stdout
        x, rate = np.frombuffer(raw, "<f4").reshape(-1, 2).astype(float), RATE
    x = resample(x, rate * speed, RATE)
    if stereo:
        return x if x.shape[1] == 2 else np.repeat(x[:, :1], 2, axis=1)
    return x.mean(axis=1) if x.shape[1] > 1 else x[:, 0]


def resample(x, old, new):
    if abs(old - new) < 1e-6:
        return x
    a, b = int(round(new)), int(round(old))
    k = np.gcd(a, b)
    a, b = a // k, b // k
    while max(a, b) > 4000:  # an odd speed: close enough at a fifth of a cent
        a, b = max(1, round(a / 2)), max(1, round(b / 2))
    return signal.resample_poly(x, a, b, axis=0)


def speed(x, factor):
    """Faster and higher, or slower and lower, like a tape."""
    return resample(x, RATE * factor, RATE)


# --- filters --------------------------------------------------------------------------------------

def _pass(x, hz, kind, order):
    sos = signal.butter(order, hz, kind, fs=RATE, output="sos")
    return signal.sosfilt(sos, x, axis=0)


def low(x, hz, order=2):
    return _pass(x, hz, "lowpass", order)


def high(x, hz, order=2):
    return _pass(x, hz, "highpass", order)


def band(x, from_hz, to_hz, order=2):
    return _pass(_pass(x, from_hz, "highpass", order), to_hz, "lowpass", order)


def bell(x, hz, gain, q=1.0):
    """Raises or lowers a region around `hz`."""
    a, w = 10 ** (gain / 40), 2 * np.pi * hz / RATE
    s, c = np.sin(w) / (2 * q), np.cos(w)
    b = [1 + s * a, -2 * c, 1 - s * a]
    return signal.lfilter(np.array(b) / (1 + s / a), np.array([1 + s / a, -2 * c, 1 - s / a]) / (1 + s / a), x, axis=0)


def shelf(x, hz, gain, side="high"):
    """Raises or lowers everything above (or below) `hz`."""
    a, w = 10 ** (gain / 40), 2 * np.pi * hz / RATE
    c, s = np.cos(w), np.sin(w) / np.sqrt(2)
    k, d = 2 * np.sqrt(a) * s, 1 if side == "high" else -1
    b = [a * ((a + 1) + d * (a - 1) * c + k), -2 * d * a * ((a - 1) + d * (a + 1) * c), a * ((a + 1) + d * (a - 1) * c - k)]
    q = [(a + 1) - d * (a - 1) * c + k, 2 * d * ((a - 1) - d * (a + 1) * c), (a + 1) - d * (a - 1) * c - k]
    return signal.lfilter(np.array(b) / q[0], np.array(q) / q[0], x, axis=0)


def sweep_low(x, hz, block=64):
    """Low-pass whose limit follows the curve `hz` (one value per sample)."""
    y, state = np.zeros_like(x), np.zeros((1, 2))
    for i in range(0, len(x), block):
        sos = signal.butter(2, float(np.clip(hz[min(i, len(hz) - 1)], 20, RATE * 0.45)), "lowpass", fs=RATE, output="sos")
        y[i:i + block], state = signal.sosfilt(sos, x[i:i + block], zi=state)
    return y


# --- shapes ---------------------------------------------------------------------------------------

def curve(points, seconds):
    """A line through (time, value) points; positive values go exponentially, as ears do."""
    at, value = np.array(points, dtype=float).T
    t = np.arange(count(seconds)) / RATE
    if (value > 0).all():
        return np.exp(np.interp(t, at, np.log(value)))
    return np.interp(t, at, value)


def shape(x, points):
    """Multiplies with a line through (time, decibels) points; silent after the last one if that is below -60."""
    at, value = np.array(points, dtype=float).T
    g = db(np.interp(times(x), at, value))
    if value[-1] <= -60:
        g[count(at[-1]):] = 0.0
    return x * (g if x.ndim == 1 else g[:, None])


def ends(x, into=0.0005, out=0.02):
    """Short fades so that nothing clicks."""
    x = x.copy()
    a, b = min(count(into), len(x) // 2), min(count(out), len(x) // 2)
    up, down = np.sin(np.linspace(0, np.pi / 2, a)) ** 2, np.cos(np.linspace(0, np.pi / 2, b)) ** 2
    x[:a] = (x[:a].T * up).T
    x[len(x) - b:] = (x[len(x) - b:].T * down).T
    return x


def onset(x, below=-30.0):
    """Index where the sound begins: the first sample within `below` decibels of its peak."""
    size = np.abs(x) if x.ndim == 1 else np.abs(x).max(axis=1)
    return int(np.argmax(size > size.max() * db(below)))


def from_onset(x, below=-30.0, lead=0.0006):
    """Cuts the silence in front."""
    return x[max(0, onset(x, below) - count(lead)):]


def fit(x, seconds):
    """Exactly this long: cut, or filled with silence."""
    n = count(seconds)
    if len(x) >= n:
        return x[:n]
    return np.concatenate([x, np.zeros((n - len(x),) + x.shape[1:])])


def unit(x):
    return x / max(1e-9, np.abs(x).max())


def layers(*parts, seconds=None):
    """Adds sounds up. A part is (sound, gain) or (sound, gain, start). Sounds are first brought to a peak of 1."""
    parts = [(p + (0.0,))[:3] for p in parts]
    n = max(count(at) + len(x) for x, _, at in parts)
    is_stereo = any(x.ndim == 2 for x, _, _ in parts)
    y = np.zeros((n, 2) if is_stereo else n)
    for x, gain, at in parts:
        if is_stereo and x.ndim == 1:
            x = np.repeat(x[:, None], 2, axis=1)
        y[count(at):count(at) + len(x)] += unit(x) * db(gain)
    return y if seconds is None else fit(y, seconds)


# --- power ----------------------------------------------------------------------------------------

def drive(x, gain, bias=0.0):
    """Rounds the peaks off: warm at 3-6 dB, torn at 20."""
    up = signal.resample_poly(x, 4, 1, axis=0) * db(gain)
    y = np.tanh(up + bias) - np.tanh(bias)
    return signal.resample_poly(y, 1, 4, axis=0) / np.tanh(max(1.0, db(gain)))


def follow(x, attack, release):
    """Envelope of a sound."""
    size = np.abs(x) if x.ndim == 1 else np.abs(x).max(axis=1)
    a, r = np.exp(-1 / (attack * RATE)), np.exp(-1 / (release * RATE))
    step = 16
    peaks = np.add.reduceat(size, np.arange(0, len(size), step)) / step
    y, now, a, r = np.empty_like(peaks), 0.0, a ** step, r ** step
    for i, s in enumerate(peaks):
        k = a if s > now else r
        now = k * now + (1 - k) * s
        y[i] = now
    return np.interp(np.arange(len(size)), np.arange(len(peaks)) * step + step / 2, y)


def squeeze(x, over=-18.0, ratio=3.0, attack=0.004, release=0.08):
    """Compressor: what is above `over` (decibels below the peak) grows only by 1/ratio."""
    e = 20 * np.log10(np.maximum(follow(x, attack, release), 1e-7) / np.abs(x).max())
    g = db(-np.maximum(0.0, e - over) * (1 - 1 / ratio))
    return x * (g if x.ndim == 1 else g[:, None])


def limit(x, ceiling=-1.0, ahead=0.0012, release=0.05):
    """Nothing above the ceiling; the gain moves smoothly and a little ahead of the peak."""
    top = float(db(ceiling))
    size = np.abs(x) if x.ndim == 1 else np.abs(x).max(axis=1)
    need = np.minimum(1.0, top / np.maximum(size, 1e-9))
    k = max(3, count(ahead) | 1)
    need = minimum_filter1d(need, 2 * k + 1)
    r = np.exp(-1 / (release * RATE))
    lifted = 1 - signal.lfilter([1 - r], [1, -r], 1 - need)
    g = uniform_filter1d(np.minimum(need, lifted), k, mode="nearest")
    return np.clip(x * (g if x.ndim == 1 else g[:, None]), -top, top)


# --- measuring ------------------------------------------------------------------------------------

_K1 = ([1.53512485958697, -2.69169618940638, 1.19839281085285], [1.0, -1.69065929318241, 0.73248077421585])
_K2 = ([1.0, -2.0, 1.0], [1.0, -1.99004745483398, 0.99007225036621])


def momentary(x):
    """Loudness (LUFS) of every 400 ms, every 10 ms, as ffmpeg's ebur128 counts it, silence around included."""
    pad = np.zeros((count(0.4),) + x.shape[1:])
    y = np.concatenate([pad, x, pad])
    for b, a in (_K1, _K2):
        y = signal.lfilter(b, a, y, axis=0)
    p = y ** 2 if y.ndim == 1 else (y ** 2).sum(axis=1)
    c = np.concatenate([[0.0], np.cumsum(p)])
    n = count(0.4)
    i = np.arange(n, len(p) + 1, count(0.01))
    return -0.691 + 10 * np.log10(np.maximum((c[i] - c[i - n]) / n, 1e-12))


def loudest(x):
    return float(momentary(x).max())


def integrated(x):
    m = momentary(x)[::10]
    m = m[m > -70]
    p = 10 ** ((m + 0.691) / 10)
    gate = -0.691 + 10 * np.log10(p.mean()) - 10
    return float(-0.691 + 10 * np.log10(p[m > gate].mean()))


def level(x, lufs, ceiling=-1.2, measure=loudest, soft=4.0):
    """Brings a sound to a loudness. Peaks that would pass the ceiling are first rounded off, then limited."""
    gain = lufs - measure(x)
    for _ in range(40):
        y = x * db(gain)
        over = 20 * np.log10(max(1e-9, np.abs(y).max())) - ceiling
        if over > 0:
            y = limit(_round(y, db(ceiling), min(over, soft)), ceiling)
        miss = lufs - measure(y)
        if abs(miss) < 0.05:
            break
        gain += miss * 0.9
    return y


def _round(y, top, over):
    """A knee that begins `over` + 3 dB below the top and bends towards it."""
    knee = top * db(-(over + 3.0))
    size = np.abs(y)
    bent = knee + (top - knee) * np.tanh((size - knee) / (top - knee))
    return np.where(size > knee, np.sign(y) * bent, y)


# --- noise and tones ------------------------------------------------------------------------------

def noise(seconds, seed, slope=0.0):
    """Noise that falls by `slope` dB per octave: 0 white, 3 pink, 6 brown."""
    n = count(seconds)
    spectrum = np.fft.rfft(dice(seed).standard_normal(n))
    f = np.maximum(np.fft.rfftfreq(n, 1 / RATE), 20.0)
    spectrum *= (f / 1000.0) ** (-slope / 6.0206)
    spectrum[0] = 0
    return unit(np.fft.irfft(spectrum, n))


def drift(seconds, seed, per_second, low_value=-1.0, high_value=1.0):
    """A smooth random line that turns about `per_second` times a second."""
    n = max(4, int(seconds * per_second) + 4)
    points = dice(seed).uniform(low_value, high_value, n)
    at = np.linspace(0, seconds, n)
    from scipy.interpolate import PchipInterpolator
    return PchipInterpolator(at, points)(np.arange(count(seconds)) / RATE)


def phase(hz):
    """Phase of a tone whose frequency follows the curve `hz`."""
    return 2 * np.pi * np.cumsum(hz) / RATE


def ring(hits, freqs, decays, gains):
    """Lets a body ring: every mode is a resonator that `hits` excites. Decay is the time to -60 dB."""
    y = np.zeros_like(hits)
    for f, d, g in zip(freqs, decays, gains):
        if f >= RATE * 0.46:
            continue
        r = 10 ** (-3 / (d * RATE))
        w = 2 * np.pi * f / RATE
        y += db(g) * signal.lfilter([np.sin(w)], [1, -2 * r * np.cos(w), r * r], hits)
    return y


def burning(hz, seconds, seed, width=70.0):
    """A tone that burns: a narrow band of noise that follows the curve `hz`. Never the clean line of an oscillator."""
    hz = np.broadcast_to(np.asarray(hz, dtype=float), (count(seconds),))
    a, b = (low(noise(seconds, seed + k), width) for k in (0, 1))
    p = phase(hz)
    return unit(a * np.cos(p) - b * np.sin(p))


def crackle(seconds, seed, per_second, size=(-24.0, 0.0), width=0.0004):
    """Random snaps, as sparks and fire make them. `per_second` may be a curve."""
    r = dice(seed)
    n = count(seconds)
    rate = np.broadcast_to(np.asarray(per_second, dtype=float), (n,))
    hit = r.random(n) < rate / RATE
    x = np.zeros(n)
    x[hit] = db(r.uniform(*size, hit.sum())) * r.choice([-1.0, 1.0], hit.sum())
    k = signal.windows.exponential(count(width * 8), 0, count(width), sym=False)
    return signal.fftconvolve(x, k * r.standard_normal(len(k)))[:n]


# --- space ----------------------------------------------------------------------------------------

def outdoors(x, seed, seconds=1.0, wet=-18.0, dark=2500.0, echoes=6, spread=0.35):
    """Answers of a landscape: a few late echoes, each duller than the one before, over a thin tail."""
    r = dice(seed)
    n = count(seconds)
    t = np.arange(n) / RATE
    answer = np.zeros(n)
    for at in np.sort(r.uniform(0.03, spread, echoes)):
        smear = r.standard_normal(count(0.012)) * np.hanning(count(0.012))
        smear = low(np.concatenate([smear, np.zeros(count(0.02))]), dark * (1 - at / (spread * 1.6)))
        i = count(at)
        k = min(len(smear), n - i)
        answer[i:i + k] += smear[:k] * np.exp(-at / (spread * 0.55)) / np.abs(smear).max()
    tail = np.zeros(n)
    for f0, f1, d in ((60, 250, 1.0), (250, 1000, 0.6), (1000, min(4000, dark * 2), 0.32)):
        tail += band(r.standard_normal(n), f0, f1) * np.exp(-6.9 * t / (seconds * d))
    tail *= np.minimum(1.0, t / 0.04)
    answer += tail / np.abs(tail).max() * 0.30
    sent = signal.fftconvolve(np.concatenate([x, np.zeros(n)]), answer)[:len(x) + n]
    dry = np.concatenate([x, np.zeros(n)])
    return dry + sent / max(1e-9, np.abs(sent).max()) * np.abs(x).max() * db(wet)


def room(x, seed, seconds=0.3, wet=-16.0, dark=6000.0):
    """A small hard room."""
    r = dice(seed)
    n = count(seconds)
    t = np.arange(n) / RATE
    answer = low(r.standard_normal(n), dark) * np.exp(-6.9 * t / seconds) * np.minimum(1.0, t / 0.002)
    sent = signal.fftconvolve(np.concatenate([x, np.zeros(n)]), answer)[:len(x) + n]
    dry = np.concatenate([x, np.zeros(n)])
    return dry + sent / max(1e-9, np.abs(sent).max()) * np.abs(x).max() * db(wet)


# --- loops ----------------------------------------------------------------------------------------

def loop(x, seconds, fade=0.4, search=0.05):
    """`seconds` of a steady sound without a seam: its end is blended into what comes before its start.

    The cut is moved by up to `search` seconds to where both sides are most alike, so tones stay in step; the ring is
    then brought to the exact length, so that several of them can be laid on top of each other.
    """
    n, f, s = count(seconds), count(fade), count(search)
    if len(x) < n + f + s:
        raise ValueError(f"loop of {seconds}s needs {(n + f + s) / RATE:.2f}s, has {len(x) / RATE:.2f}s")
    m = x if x.ndim == 1 else x.mean(axis=1)
    head = m[:f]
    best, shift = -2.0, 0
    for k in range(0, s, 4):
        tail = m[n + k:n + k + f]
        like = float(np.dot(head, tail) / (np.linalg.norm(head) * np.linalg.norm(tail) + 1e-9))
        if like > best:
            best, shift = like, k
    n += shift
    t = np.linspace(0, 1, f)
    # Sounds that are alike add up as amplitudes, others as powers.
    c = np.clip(best, 0.0, 1.0)
    up = c * t + (1 - c) * np.sin(t * np.pi / 2)
    down = c * (1 - t) + (1 - c) * np.cos(t * np.pi / 2)
    y = x[:n].copy()
    if x.ndim == 2:
        up, down = up[:, None], down[:, None]
    y[:f] = x[:f] * up + x[n:n + f] * down
    return signal.resample(y, count(seconds), axis=0)


def endless(x, change):
    """Applies a filter or an overdrive to a loop as if it went round for ever, so that its seam stays closed."""
    n = len(x)
    return change(np.concatenate([x, x, x]))[n:2 * n]


# --- writing --------------------------------------------------------------------------------------

def save(path, x, quality=3.0, endless=False):
    """Writes .wav (16 bit, 32 kHz) or .ogg (Vorbis, 44.1 kHz). An endless sound is converted as a ring."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    x = x - x.mean(axis=0)
    rate = 32000 if path.suffix == ".wav" else 44100
    if endless:  # the Fourier way takes a sound for a ring, so the seam stays closed
        y = signal.resample(x, int(round(len(x) * rate / RATE)), axis=0)
    else:
        y = resample(x, RATE, rate)
    y = np.clip(y, -db(-1.0), db(-1.0))
    if path.suffix == ".wav":
        dither = (dice(1).random(y.shape) - dice(2).random(y.shape)) / 32768
        sf.write(str(path), y + dither, rate, subtype="PCM_16")
        return
    subprocess.run(
        ["ffmpeg", "-y", "-v", "error", "-f", "f32le", "-ar", str(rate), "-ac", str(1 if y.ndim == 1 else 2), "-i", "-",
         "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-c:a", "libvorbis", "-q:a", str(quality), str(path)],
        input=np.asarray(y, dtype="<f4").tobytes(), check=True)

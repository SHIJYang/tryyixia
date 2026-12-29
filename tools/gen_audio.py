#!/usr/bin/env python3
"""Synthesises Tiny Isle's original soundtrack, ambience and sound effects.

All audio is original (CC0) and generated with numpy; no external samples.
Output: assets/audio/{music,ambience,sfx}/*.wav (22050 Hz, 16-bit mono).
"""

from __future__ import annotations

import wave
from pathlib import Path

import numpy as np

SR = 22050
ROOT = Path(__file__).resolve().parent.parent / "assets" / "audio"
RNG = np.random.default_rng(20261228)


def save_wav(path: Path, data: np.ndarray, sr: int = SR) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    data = np.clip(data, -1.0, 1.0)
    pcm = (data * 32767.0).astype("<i2")
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(sr)
        w.writeframes(pcm.tobytes())


def t_axis(dur: float, sr: int = SR) -> np.ndarray:
    return np.arange(int(dur * sr)) / sr


def env_ad(t: np.ndarray, a: float, d: float, curve: float = 2.0) -> np.ndarray:
    x = np.zeros_like(t)
    rise = t < a
    x[rise] = t[rise] / max(a, 1e-5)
    fall = ~rise
    x[fall] = np.exp(-curve * (t[fall] - a) / max(d, 1e-5))
    return x


def note(freq: float, dur: float, amp: float = 0.25, kind: str = "sine", decay: float = 2.5) -> np.ndarray:
    t = t_axis(dur)
    if kind == "sine":
        w = np.sin(2 * np.pi * freq * t)
    elif kind == "bell":
        w = np.sin(2 * np.pi * freq * t) + 0.45 * np.sin(2 * np.pi * freq * 2.01 * t) + 0.2 * np.sin(2 * np.pi * freq * 3.02 * t)
    elif kind == "kalimba":
        w = np.sin(2 * np.pi * freq * t) + 0.35 * np.sin(2 * np.pi * freq * 2.0 * t) * np.exp(-t * 18) + 0.15 * np.sin(2 * np.pi * freq * 5.4 * t) * np.exp(-t * 30)
    elif kind == "pluck":
        w = np.sign(np.sin(2 * np.pi * freq * t)) * 0.35 + np.sin(2 * np.pi * freq * t) * 0.65
    elif kind == "soft":
        w = np.sin(2 * np.pi * freq * t) + 0.25 * np.sin(2 * np.pi * freq * 2 * t) + 0.1 * np.sin(2 * np.pi * freq * 3 * t)
    else:
        w = np.sin(2 * np.pi * freq * t)
    env = env_ad(t, 0.01, decay, 2.2 if kind != "soft" else 1.2)
    return amp * w * env


def lowpass(sig: np.ndarray, cutoff: float) -> np.ndarray:
    # One-pole low-pass via FFT mask (simple and loop-friendly).
    spec = np.fft.rfft(sig)
    freqs = np.fft.rfftfreq(len(sig), 1.0 / SR)
    mask = 1.0 / (1.0 + (freqs / cutoff) ** 2)
    return np.fft.irfft(spec * mask, n=len(sig))


def highpass(sig: np.ndarray, cutoff: float) -> np.ndarray:
    spec = np.fft.rfft(sig)
    freqs = np.fft.rfftfreq(len(sig), 1.0 / SR)
    mask = 1.0 - 1.0 / (1.0 + (freqs / cutoff) ** 2)
    return np.fft.irfft(spec * mask, n=len(sig))


def ocean_noise(dur: float, smooth: float = 500.0) -> np.ndarray:
    n = int(dur * SR)
    raw = RNG.standard_normal(n)
    colored = lowpass(raw, smooth)
    colored = colored / (np.max(np.abs(colored)) + 1e-9)
    # periodic swell
    t = np.arange(n) / SR
    swell = 0.45 + 0.35 * np.sin(2 * np.pi * t / 6.0) + 0.2 * np.sin(2 * np.pi * t / 3.0 + 1.2)
    return colored * swell


def midi(note_num: float) -> float:
    return 440.0 * 2 ** ((note_num - 69) / 12)


def make_day_bgm() -> np.ndarray:
    dur = 32.0
    n = int(dur * SR)
    out = np.zeros(n)
    # Warm chord progression (D major / B minor / G / A) with pad + kalimba arpeggio.
    chords = [
        (50, 57, 62, 66),  # D
        (47, 54, 59, 62),  # Bm
        (43, 50, 55, 59),  # G
        (45, 52, 57, 61),  # A
    ]
    bar = 4.0
    t = np.arange(n) / SR
    # pad
    for b in range(8):
        root = chords[b % 4]
        start = int(b * bar * SR)
        ln = int(bar * SR)
        seg = np.zeros(ln)
        tt = np.arange(ln) / SR
        for k, m in enumerate(root):
            f = midi(m)
            seg += (0.11 - k * 0.012) * np.sin(2 * np.pi * f * tt + 0.25 * k) * (0.75 + 0.25 * np.sin(2 * np.pi * 0.5 * tt + k))
            seg += 0.03 * np.sin(2 * np.pi * f * 2 * tt)
        fade = np.minimum(tt / 0.8, 1.0) * np.minimum((bar - tt) / 0.8, 1.0)
        out[start:start + ln] += seg * fade
    # kalimba melody: pentatonic-ish D major
    scale = [62, 64, 66, 69, 71, 74, 76, 78]
    pattern = [0, 2, 4, 3, 5, 4, 2, 1, 0, 3, 2, 4, 6, 4, 3, 2]
    for step in range(64):
        t0 = step * 0.5
        if (step % 8) in (6,):
            continue
        chord_root = chords[int(t0 // bar) % 4][0]
        idx = pattern[step % len(pattern)]
        m = chord_root + 12 + [0, 2, 4, 7, 9, 12, 14, 16][idx % 8]
        # keep in a pleasant range
        while m > 86:
            m -= 12
        freq = midi(m)
        amp = 0.13 if step % 4 == 0 else 0.085
        sig = note(freq, 1.6, amp, "kalimba", 0.9)
        start = int(t0 * SR)
        end = min(n, start + len(sig))
        out[start:end] += sig[: end - start]
    # soft bass pulses
    for b in range(16):
        m = chords[(b // 2) % 4][0] - 12
        sig = note(midi(m), 1.6, 0.16, "sine", 1.8)
        start = int(b * 2.0 * SR)
        end = min(n, start + len(sig))
        out[start:end] += sig[: end - start]
    # gentle ocean bed
    out += 0.055 * ocean_noise(dur, 450.0)[:n]
    out = np.tanh(out * 1.15) * 0.9
    return out


def make_night_bgm() -> np.ndarray:
    dur = 36.0
    n = int(dur * SR)
    out = np.zeros(n)
    chords = [
        (45, 52, 57, 60),  # Am
        (41, 48, 53, 57),  # F
        (48, 55, 60, 64),  # C
        (43, 50, 55, 59),  # G
    ]
    bar = 4.5
    for b in range(8):
        root = chords[b % 4]
        start = int(b * bar * SR)
        ln = int(bar * SR)
        tt = np.arange(ln) / SR
        seg = np.zeros(ln)
        for k, m in enumerate(root):
            f = midi(m)
            seg += (0.12 - k * 0.015) * np.sin(2 * np.pi * f * tt + 0.4 * k)
            seg += 0.035 * np.sin(2 * np.pi * f * 2.0 * tt + 0.6)
        fade = np.minimum(tt / 1.0, 1.0) * np.minimum((bar - tt) / 1.0, 1.0)
        out[start:start + ln] += seg * fade
    # sparse glass bells
    bells = [(0.5, 74), (1.75, 69), (3.0, 72), (5.0, 76), (6.5, 71), (8.0, 69), (9.75, 72), (11.25, 67), (13.5, 71), (15.5, 69),
             (18.5, 74), (19.75, 72), (21.0, 76), (23.5, 71), (25.0, 69), (27.0, 74), (28.5, 72), (30.5, 67), (32.0, 69), (34.0, 74)]
    for t0, m in bells:
        sig = note(midi(m), 2.8, 0.095, "bell", 0.75)
        start = int(t0 * SR)
        end = min(n, start + len(sig))
        out[start:end] += sig[: end - start]
    # deep slow swell
    out += 0.045 * ocean_noise(dur, 280.0)[:n]
    out = np.tanh(out * 1.1) * 0.9
    return out


def make_ambience() -> np.ndarray:
    dur = 12.0
    n = int(dur * SR)
    t = np.arange(n) / SR
    surf = ocean_noise(dur, 700.0)
    surf2 = ocean_noise(dur, 220.0)
    swell = 0.55 + 0.45 * np.sin(2 * np.pi * t / 6.0 - 0.8)
    hiss = highpass(RNG.standard_normal(n), 2500.0)
    hiss = hiss / (np.max(np.abs(hiss)) + 1e-9)
    out = 0.55 * surf * swell + 0.35 * surf2 + 0.12 * hiss * (0.5 + 0.5 * np.sin(2 * np.pi * t / 6.0 - 0.4)) ** 2
    return np.clip(out * 1.3, -1, 1) * 0.85


def tone_seq(notes: list[tuple[float, float, float]], dur: float, kind: str = "sine", decay: float = 4.0, amp: float = 0.4) -> np.ndarray:
    n = int(dur * SR)
    out = np.zeros(n)
    for start_s, freq, a in notes:
        sig = note(freq, dur, a * amp, kind, decay)
        s = int(start_s * SR)
        e = min(n, s + len(sig))
        if e > s:
            out[s:e] += sig[: e - s]
    return out


def sweep(f0: float, f1: float, dur: float, amp: float = 0.4, kind: str = "sine", decay: float = 2.5) -> np.ndarray:
    t = t_axis(dur)
    f = f0 * (f1 / f0) ** (t / dur)
    ph = 2 * np.pi * np.cumsum(f) / SR
    if kind == "sine":
        w = np.sin(ph)
    elif kind == "tri":
        w = 2 / np.pi * np.arcsin(np.sin(ph))
    elif kind == "saw":
        w = 2 * ((ph / (2 * np.pi)) % 1.0) - 1
    else:
        w = np.sin(ph)
    return amp * w * env_ad(t, 0.006, decay, 2.0)


def noise_burst(dur: float, amp: float = 0.4, cutoff: float = 1800.0, decay: float = 0.3, attack: float = 0.004) -> np.ndarray:
    n = int(dur * SR)
    raw = RNG.standard_normal(n)
    sig = lowpass(raw, cutoff)
    sig = sig / (np.max(np.abs(sig)) + 1e-9)
    t = np.arange(n) / SR
    env = env_ad(t, attack, decay, 2.5)
    return amp * sig * env


def mix(*parts: tuple[np.ndarray, float]) -> np.ndarray:
    length = max(int(len(p) * 1.0) + int(0.0) for p, _ in parts)
    out = np.zeros(length)
    for sig, gain in parts:
        out[: len(sig)] += sig * gain
    return out


def place(out: np.ndarray, sig: np.ndarray, t0: float, gain: float = 1.0) -> None:
    s = int(t0 * SR)
    e = min(len(out), s + len(sig))
    if e > s:
        out[s:e] += sig[: e - s] * gain


def make_sfx() -> dict[str, np.ndarray]:
    sfx: dict[str, np.ndarray] = {}

    # UI click: crisp wood/glass tick
    out = np.zeros(int(0.16 * SR))
    place(out, tone_seq([(0.0, 880, 1.0)], 0.10, "sine", 10.0, 0.35), 0)
    place(out, noise_burst(0.05, 0.25, 5000, 0.05), 0)
    sfx["ui_click"] = out

    # Build placement: thump + wooden knock
    out = np.zeros(int(0.42 * SR))
    place(out, sweep(150, 65, 0.22, 0.55, "sine", 4.0), 0)
    place(out, tone_seq([(0.0, 220, 1.0), (0.03, 330, 0.5)], 0.2, "kalimba", 5.0, 0.28), 0)
    place(out, noise_burst(0.12, 0.22, 1800, 0.10), 0.01)
    sfx["place"] = out

    # Upgrade: rising bright arpeggio
    out = np.zeros(int(0.8 * SR))
    place(out, tone_seq([(0.0, 523, 0.8), (0.08, 659, 0.85), (0.16, 784, 0.9), (0.24, 1047, 1.0)], 0.55, "kalimba", 2.6, 0.3), 0)
    place(out, sweep(300, 900, 0.25, 0.12, "sine", 2.0), 0.0)
    sfx["upgrade"] = out

    # Raise foundation: low stone scrape + thunk
    out = np.zeros(int(0.5 * SR))
    place(out, noise_burst(0.35, 0.35, 700, 0.25, 0.03), 0)
    place(out, sweep(120, 55, 0.24, 0.5, "sine", 4.0), 0.22)
    sfx["raise"] = out

    # Sell: coin/pebble cascade down
    out = np.zeros(int(0.5 * SR))
    for i, f in enumerate([1318, 1175, 988, 880]):
        place(out, tone_seq([(0.0, f, 1.0)], 0.2, "kalimba", 5.0, 0.22), i * 0.055)
    sfx["sell"] = out

    # Pearl collect: sparkly two-note
    out = np.zeros(int(0.55 * SR))
    place(out, tone_seq([(0.0, 1568, 1.0)], 0.35, "bell", 3.0, 0.3), 0)
    place(out, tone_seq([(0.07, 2093, 0.9)], 0.4, "bell", 3.0, 0.24), 0)
    sfx["collect_pearl"] = out

    # Wood collect: soft hollow knock up
    out = np.zeros(int(0.35 * SR))
    place(out, tone_seq([(0.0, 392, 1.0), (0.06, 523, 0.7)], 0.25, "kalimba", 4.5, 0.3), 0)
    place(out, noise_burst(0.08, 0.2, 1400, 0.07), 0)
    sfx["collect_wood"] = out

    # Harpoon fire: tight twang
    out = np.zeros(int(0.3 * SR))
    place(out, sweep(1400, 420, 0.16, 0.38, "tri", 4.0), 0)
    place(out, noise_burst(0.05, 0.22, 4200, 0.04), 0)
    sfx["harpoon"] = out

    # Mortar fire: hollow thoomp
    out = np.zeros(int(0.6 * SR))
    place(out, sweep(180, 48, 0.35, 0.65, "sine", 3.0), 0)
    place(out, noise_burst(0.22, 0.38, 900, 0.16), 0)
    sfx["mortar_fire"] = out

    # Explosion: low boom + noise tail
    out = np.zeros(int(1.0 * SR))
    place(out, sweep(140, 34, 0.5, 0.75, "sine", 3.0), 0)
    place(out, noise_burst(0.75, 0.55, 1300, 0.32), 0.02)
    place(out, noise_burst(0.3, 0.25, 4200, 0.12), 0.0)
    sfx["explosion"] = out

    # Enemy hit: short wet tick
    out = np.zeros(int(0.16 * SR))
    place(out, noise_burst(0.07, 0.28, 2400, 0.045), 0)
    place(out, sweep(520, 280, 0.08, 0.22, "tri", 5.0), 0)
    sfx["hit"] = out

    # Enemy death: bubble pop + down chirp
    out = np.zeros(int(0.42 * SR))
    place(out, sweep(620, 180, 0.2, 0.4, "sine", 3.5), 0)
    place(out, tone_seq([(0.03, 932, 0.5)], 0.18, "sine", 5.0, 0.25), 0)
    place(out, noise_burst(0.2, 0.22, 1600, 0.11), 0.02)
    sfx["enemy_die"] = out

    # Ebb horn: deep brass swell (the signature ability)
    out = np.zeros(int(2.2 * SR))
    t = t_axis(2.2)
    horn = np.zeros_like(t)
    for f, a in [(110, 0.5), (165, 0.3), (220, 0.25), (330, 0.12)]:
        ph = 2 * np.pi * f * t
        horn += a * (np.sin(ph) + 0.35 * np.sin(2 * ph) + 0.18 * np.sin(3 * ph))
    env = np.minimum(t / 0.12, 1.0) * np.exp(-np.maximum(t - 0.7, 0) / 0.75)
    surf = lowpass(RNG.standard_normal(len(t)), 1800.0)
    surf = surf / (np.max(np.abs(surf)) + 1e-9)
    env2 = np.minimum(t / 0.05, 1.0) * np.exp(-t / 0.35)
    out += horn * env * 0.34 + surf * env2 * 0.35
    sfx["horn"] = out

    # Wave bell / tide call: two deep bell strikes
    out = np.zeros(int(2.0 * SR))
    place(out, tone_seq([(0.0, 196, 1.0)], 1.6, "bell", 1.5, 0.4), 0)
    place(out, noise_burst(0.5, 0.25, 2600, 0.25), 0)
    place(out, tone_seq([(0.55, 147, 0.8)], 1.3, "bell", 1.5, 0.34), 0.0)
    sfx["wave_bell"] = out

    # Core hit: alarm thump + dissonant clang
    out = np.zeros(int(0.75 * SR))
    place(out, sweep(160, 50, 0.3, 0.6, "saw", 4.0), 0)
    place(out, tone_seq([(0.0, 233, 0.6), (0.0, 247, 0.5)], 0.5, "bell", 3.0, 0.3), 0)
    sfx["core_hit"] = out

    # Repair core: warm rising chime
    out = np.zeros(int(0.8 * SR))
    place(out, tone_seq([(0.0, 440, 0.7), (0.09, 554, 0.8), (0.18, 659, 0.9)], 0.55, "soft", 2.5, 0.3), 0)
    sfx["repair"] = out

    # Error: soft double low click
    out = np.zeros(int(0.25 * SR))
    place(out, tone_seq([(0.0, 196, 0.8)], 0.12, "tri", 6.0, 0.3), 0)
    place(out, tone_seq([(0.08, 165, 0.8)], 0.14, "tri", 6.0, 0.3), 0)
    sfx["error"] = out

    # Heal pulse: airy shimmer
    out = np.zeros(int(0.5 * SR))
    place(out, tone_seq([(0.0, 880, 0.6), (0.05, 1109, 0.6), (0.1, 1318, 0.7)], 0.35, "sine", 4.0, 0.22), 0)
    sfx["heal"] = out

    # Victory: bright fanfare arpeggio + chord
    out = np.zeros(int(2.4 * SR))
    fan = [(0.0, 523), (0.12, 659), (0.24, 784), (0.36, 1047), (0.60, 784), (0.72, 1047), (0.84, 1318)]
    for t0, f in fan:
        place(out, note(f, 1.2, 0.32, "kalimba", 1.6), t0)
    for f in [261, 329, 392, 523]:
        place(out, note(f, 1.6, 0.16, "soft", 1.4), 0.9)
    sfx["victory"] = out

    # Defeat: falling minor tones
    out = np.zeros(int(2.2 * SR))
    for i, (t0, f) in enumerate([(0.0, 392), (0.30, 349), (0.60, 311), (0.95, 261)]):
        place(out, note(f, 1.3, 0.3, "bell", 1.4), t0)
    place(out, sweep(180, 60, 1.4, 0.3, "sine", 2.2), 0.4)
    sfx["defeat"] = out

    # Tide call whoosh
    out = np.zeros(int(1.0 * SR))
    place(out, noise_burst(0.9, 0.4, 1200, 0.45, 0.15), 0)
    place(out, sweep(220, 520, 0.5, 0.16, "sine", 2.5), 0.05)
    sfx["whoosh"] = out

    return sfx


def main() -> None:
    print("synthesising music...")
    save_wav(ROOT / "music" / "bgm_day.wav", make_day_bgm())
    save_wav(ROOT / "music" / "bgm_night.wav", make_night_bgm())
    save_wav(ROOT / "ambience" / "waves.wav", make_ambience())
    print("synthesising sfx...")
    for name, data in make_sfx().items():
        save_wav(ROOT / "sfx" / f"{name}.wav", data)
    total = sum(p.stat().st_size for p in ROOT.rglob("*.wav"))
    print(f"wrote audio files under {ROOT} ({total / 1e6:.2f} MB)")


if __name__ == "__main__":
    main()

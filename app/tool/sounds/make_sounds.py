#!/usr/bin/env python3
"""Synthesises RommDeck's own UI sounds (design 07 §7.2, 05 §5.5).

One short WAV per sound event of the theme tokens, written to
app/assets/sounds/<event>.wav (48 kHz, 16-bit, mono). Nothing is sampled or
downloaded: every sound is built here from sine partials, filtered noise and
envelopes, to fit RommDeck's default look, "bright, glassy and springy". They
are soft and short: taps and chimes on glass, swishes of air, and a spring
for picking up and placing Home tiles. The noise comes from a seeded
generator, so a run reproduces the same files.

The sounds are RommDeck's own work, dedicated to the public domain under
CC0 1.0 (see NOTICE.md), so theme makers may reuse them freely. This script
is part of RommDeck (GPL-3.0).

Usage (from the repository root; Python 3.9+, standard library only):

    python3 -I app/tool/sounds/make_sounds.py [--out DIR]

Changing a sound: edit its recipe in SOUNDS, run the script, listen, and
commit the script with the files it wrote.
"""

import argparse
import math
import os
import random
import struct
import wave

RATE = 48_000
TAU = 2 * math.pi

# Glass rings with inharmonic partials: (frequency ratio, level, decay
# relative to the fundamental's).
GLASS = [(1.0, 1.0, 1.0), (2.0, 0.22, 0.55), (2.76, 0.16, 0.35), (5.4, 0.05, 0.18)]
# A rounder, warmer voice for the attention sounds (error, conflict).
WARM = [(1.0, 1.0, 1.0), (2.0, 0.28, 0.6), (3.0, 0.08, 0.4)]

# Note frequencies (equal temperament, A4 = 440 Hz).
NOTE = {
    "F#4": 369.99, "G4": 392.00, "A4": 440.00, "C5": 523.25, "E5": 659.25,
    "A5": 880.00, "C6": 1046.50, "D6": 1174.66, "E6": 1318.51, "G6": 1567.98,
    "A6": 1760.00, "B6": 1975.53, "C7": 2093.00, "D7": 2349.32, "C8": 4186.01,
}


def silence(seconds):
    return [0.0] * int(seconds * RATE)


def mix(into, sound, at=0.0, gain=1.0):
    """Adds `sound` into `into` starting `at` seconds in, growing it as needed."""
    start = int(at * RATE)
    end = start + len(sound)
    if end > len(into):
        into.extend([0.0] * (end - len(into)))
    for i, v in enumerate(sound):
        into[start + i] += v * gain
    return into


def tone(freq, seconds, decay, partials=GLASS, attack=0.0015, glide=None, spring=None):
    """A struck tone: partials over an exponential decay (`decay` is the time
    constant in seconds). `glide` = (ratio at start, glide time constant):
    the pitch starts at freq * ratio and eases to freq. `spring` =
    (ratio at start, damping, frequency in Hz): the pitch springs from
    freq * ratio to freq, overshooting a little like the UI's focus spring."""
    n = int(seconds * RATE)
    out = [0.0] * n
    phases = [0.0] * len(partials)
    for i in range(n):
        t = i / RATE
        f = freq
        if glide is not None:
            ratio, g = glide
            f = freq * (1 + (ratio - 1) * math.exp(-t / g))
        if spring is not None:
            ratio, zeta, hz = spring
            w = TAU * hz
            wd = w * math.sqrt(max(1e-9, 1 - zeta * zeta))
            f = freq * (1 + (ratio - 1) * math.exp(-zeta * w * t) * math.cos(wd * t))
        rise = min(1.0, t / attack) if attack > 0 else 1.0
        v = 0.0
        for k, (r, level, d) in enumerate(partials):
            phases[k] += TAU * f * r / RATE
            v += level * math.sin(phases[k]) * math.exp(-t / (decay * d))
        out[i] = v * rise
    return out


def noise(seconds, lo, hi, seed, shape="swell", q=1.4):
    """Band-passed noise whose centre sweeps from `lo` to `hi` Hz (a
    state-variable filter), under a swell (rise then fall) or a quick puff."""
    rng = random.Random(seed)
    n = int(seconds * RATE)
    out = [0.0] * n
    low = band = 0.0
    for i in range(n):
        x = i / max(1, n - 1)
        centre = lo * (hi / lo) ** x
        f = 2 * math.sin(math.pi * min(centre, RATE / 6) / RATE)
        white = rng.uniform(-1.0, 1.0)
        high = white - low - band / q
        band += f * high
        low += f * band
        if shape == "swell":
            env = math.sin(math.pi * x) ** 1.5
        else:  # puff
            env = (1 - x) ** 3 * min(1.0, x * 40)
        out[i] = band * env
    return out


def lowpass(sound, cutoff):
    """A gentle one-pole low-pass, to keep the top end soft."""
    a = 1 - math.exp(-TAU * cutoff / RATE)
    y = 0.0
    out = []
    for v in sound:
        y += a * (v - y)
        out.append(y)
    return out


def finish(sound, peak_db, tail=0.006):
    """Normalises to `peak_db` dBFS and fades the last few milliseconds out,
    so no sound ends in a click."""
    peak = max(1e-9, max(abs(v) for v in sound))
    gain = 10 ** (peak_db / 20) / peak
    n = len(sound)
    fade = int(tail * RATE)
    out = []
    for i, v in enumerate(sound):
        g = gain
        if i >= n - fade:
            g *= (n - i) / fade
        out.append(v * g)
    return out


def navigate():
    s = tone(2350, 0.035, 0.009, partials=GLASS[:2], attack=0.0008)
    mix(s, noise(0.004, 5000, 7000, seed=1, shape="puff"), gain=0.12)
    return finish(lowpass(s, 9000), -22)


def select():
    s = tone(NOTE["G6"], 0.12, 0.045, spring=(0.94, 0.45, 18))
    mix(s, tone(NOTE["C7"], 0.10, 0.035), at=0.018, gain=0.5)
    return finish(lowpass(s, 9000), -14)


def back():
    s = tone(NOTE["D6"], 0.11, 0.04, glide=(1.06, 0.03))
    mix(s, tone(NOTE["A5"], 0.09, 0.035), at=0.02, gain=0.45)
    return finish(lowpass(s, 8000), -15)


def tab():
    s = lowpass(noise(0.07, 1800, 4200, seed=2, q=1.2), 5000)
    s = [v * 0.3 for v in s]
    mix(s, tone(NOTE["A6"], 0.09, 0.025), at=0.012, gain=0.6)
    return finish(lowpass(s, 7000), -17)


def folder_open():
    s = tone(NOTE["E6"], 0.16, 0.07)
    mix(s, tone(NOTE["B6"], 0.15, 0.07), at=0.055, gain=0.85)
    mix(s, lowpass(noise(0.12, 1500, 4000, seed=3), 5000), gain=0.12)
    return finish(lowpass(s, 9000), -14)


def folder_close():
    s = tone(NOTE["B6"], 0.14, 0.06)
    mix(s, tone(NOTE["E6"], 0.13, 0.065), at=0.05, gain=0.8)
    mix(s, lowpass(noise(0.11, 4000, 1500, seed=4), 5000), gain=0.1)
    return finish(lowpass(s, 8500), -15)


def launch():
    s = silence(0.65)
    for k, (note, at) in enumerate([("C6", 0.0), ("E6", 0.045), ("G6", 0.09), ("C7", 0.135)]):
        mix(s, tone(NOTE[note], 0.5, 0.22), at=at, gain=1.0 - 0.1 * k)
    mix(s, tone(NOTE["C5"], 0.5, 0.3, partials=WARM), gain=0.3)
    mix(s, lowpass(noise(0.42, 600, 4500, seed=5), 5000), gain=0.18)
    return finish(lowpass(s, 9000), -11)


def error():
    s = tone(NOTE["G4"], 0.16, 0.09, partials=WARM, attack=0.004)
    mix(s, tone(NOTE["F#4"], 0.16, 0.1, partials=WARM, attack=0.004), at=0.11)
    return finish(lowpass(s, 3000), -13)


def notification():
    s = tone(NOTE["G6"], 0.4, 0.18)
    mix(s, tone(NOTE["D7"], 0.34, 0.17), at=0.08, gain=0.8)
    return finish(lowpass(s, 9000), -14)


def swap():
    s = lowpass(noise(0.26, 700, 3200, seed=6, q=1.6), 4000)
    s = [v * 0.5 for v in s]
    mix(s, tone(NOTE["A5"], 0.26, 0.12, glide=(0.67, 0.06)), at=0.02, gain=0.5)
    return finish(lowpass(s, 6500), -15)


def download_done():
    s = silence(0.62)
    for note, at in [("C6", 0.0), ("E6", 0.07), ("G6", 0.14)]:
        mix(s, tone(NOTE[note], 0.48, 0.25), at=at)
    mix(s, tone(NOTE["C8"], 0.1, 0.06, partials=GLASS[:1]), at=0.14, gain=0.12)
    return finish(lowpass(s, 10000), -12)


def sync_done():
    s = tone(NOTE["A5"], 0.3, 0.15)
    mix(s, tone(NOTE["E6"], 0.33, 0.15), at=0.09, gain=0.85)
    return finish(lowpass(s, 8000), -16)


def conflict():
    s = silence(0.38)
    for note, at in [("E6", 0.0), ("C6", 0.1), ("E6", 0.2)]:
        mix(s, tone(NOTE[note], 0.18, 0.07, partials=WARM, attack=0.003), at=at)
    return finish(lowpass(s, 6000), -14)


def edit_pickup():
    s = tone(780, 0.16, 0.07, spring=(0.66, 0.35, 14))
    mix(s, noise(0.005, 4000, 6000, seed=7, shape="puff"), gain=0.1)
    return finish(lowpass(s, 8000), -15)


def edit_place():
    s = tone(600, 0.17, 0.065, spring=(1.5, 0.4, 12))
    mix(s, tone(180, 0.06, 0.02, partials=WARM[:1], attack=0.001), gain=0.7)
    return finish(lowpass(s, 7000), -14)


def toggle():
    s = tone(2800, 0.03, 0.006, partials=GLASS[:2], attack=0.0005)
    mix(s, tone(3400, 0.035, 0.008, partials=GLASS[:2], attack=0.0005), at=0.028, gain=0.8)
    return finish(lowpass(s, 10000), -18)


# Every event of the theme tokens (07 §7.2), in their order.
SOUNDS = {
    "navigate": navigate,
    "select": select,
    "back": back,
    "tab": tab,
    "folder_open": folder_open,
    "folder_close": folder_close,
    "launch": launch,
    "error": error,
    "notification": notification,
    "swap": swap,
    "download_done": download_done,
    "sync_done": sync_done,
    "conflict": conflict,
    "edit_pickup": edit_pickup,
    "edit_place": edit_place,
    "toggle": toggle,
}


def write(path, sound):
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        frames = b"".join(
            struct.pack("<h", max(-32768, min(32767, int(round(v * 32767))))) for v in sound
        )
        w.writeframes(frames)


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    default_out = os.path.normpath(os.path.join(here, "..", "..", "assets", "sounds"))
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", default=default_out, help="where the WAV files go")
    args = parser.parse_args()
    os.makedirs(args.out, exist_ok=True)
    for name, make in SOUNDS.items():
        sound = make()
        path = os.path.join(args.out, f"{name}.wav")
        write(path, sound)
        print(f"{name:14} {len(sound) / RATE * 1000:5.0f} ms  {os.path.getsize(path):6d} bytes")


if __name__ == "__main__":
    main()

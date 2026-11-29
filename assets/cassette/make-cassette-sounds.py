#!/usr/bin/env python3
"""Генерация звуков кассеты: вставка и извлечение."""
import math
import os
import random
import struct
import wave

SR = 44100
OUT = os.path.expanduser("~/.local/share/ember/sounds")


def save(name, samples, peak=0.8):
    os.makedirs(OUT, exist_ok=True)
    m = max(1e-6, max(abs(x) for x in samples))
    k = peak / m
    data = b"".join(struct.pack("<h", int(max(-1, min(1, x * k)) * 32767))
                    for x in samples)
    with wave.open(os.path.join(OUT, name + ".wav"), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(data)
    print("звук:", name, f"{len(samples)/SR:.2f}s")


def noise_click(dur=0.004, amp=1.0):
    n = int(SR * dur)
    return [random.uniform(-1, 1) * math.exp(-i / max(1, n / 3)) * amp
            for i in range(n)]


def thunk(freq=90, dur=0.16, amp=1.0):
    out = []
    n = int(SR * dur)
    for i in range(n):
        t = i / SR
        env = math.exp(-t * 22)
        f = freq * (1.0 + 0.4 * math.exp(-t * 40))
        s = math.sin(2 * math.pi * f * t) * 0.8
        s += math.sin(2 * math.pi * f * 2.01 * t) * 0.2
        out.append(s * env * amp)
    return out


def whirr(dur=0.42, amp=0.5):
    out = []
    n = int(SR * dur)
    phase = 0.0
    for i in range(n):
        t = i / SR
        f = 42 + 8 * math.sin(2 * math.pi * 2.2 * t)
        phase += 2 * math.pi * f / SR
        saw = 2 * (phase / (2 * math.pi) % 1.0) - 1.0
        trem = 0.55 + 0.45 * math.sin(2 * math.pi * 26 * t)
        env = math.sin(math.pi * min(1.0, t / dur)) ** 0.6
        out.append(saw * trem * env * amp)
    return out


def rattle(dur=0.22, amp=0.4):
    out = []
    n = int(SR * dur)
    for i in range(n):
        t = i / SR
        gate = 1.0 if int(t / 0.028) % 2 == 0 else 0.0
        env = math.exp(-t * 9)
        out.append(random.uniform(-1, 1) * gate * env * amp)
    return out


def insert_sound():
    s = []
    s += noise_click(0.005, 0.7)
    s += thunk(95, 0.16, 0.8)
    s += whirr(0.42, 0.55)
    s += [0.0] * int(SR * 0.02)
    s += noise_click(0.004, 0.6)
    s += thunk(70, 0.10, 0.5)
    return s


def eject_sound():
    s = []
    s += noise_click(0.004, 0.7)
    s += thunk(120, 0.08, 0.5)
    s += [0.0] * int(SR * 0.03)
    s += thunk(60, 0.14, 0.7)
    s += rattle(0.20, 0.45)
    s += [0.0] * int(SR * 0.01)
    s += noise_click(0.006, 0.5)
    return s


if __name__ == "__main__":
    random.seed(7)
    save("cassette-in", insert_sound(), peak=0.75)
    save("cassette-out", eject_sound(), peak=0.75)

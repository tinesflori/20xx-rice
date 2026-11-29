#!/usr/bin/env python3
"""
Генератор обоев по умолчанию: тёмная «угольная» композиция
под палитру 20XX. Кладёт результат в ~/.wallpapers/ember.png
"""
import os
from PIL import Image, ImageDraw, ImageFilter

W, H = 1366, 768
OUT = os.path.expanduser("~/.wallpapers")

BG_TOP = (12, 7, 8)
BG_BOT = (30, 17, 20)
RED = (217, 74, 90)
RED_HI = (255, 107, 122)
DEEP = (130, 30, 44)


def vgrad(w, h, top, bot):
    img = Image.new("RGB", (w, h))
    d = ImageDraw.Draw(img)
    for y in range(h):
        t = y / max(1, h - 1)
        d.line([(0, y), (w, y)],
               fill=tuple(int(top[i] + (bot[i] - top[i]) * t) for i in range(3)))
    return img


def blob(draw, cx, cy, r, color, steps=72, max_a=130, power=1.6):
    for i in range(steps, 0, -1):
        rr = r * i / steps
        a = int(max_a * (1 - i / steps) ** power) + 3
        draw.ellipse([cx - rr, cy - rr, cx + rr, cy + rr],
                     fill=tuple(int(c * a / 255) for c in color))


def main():
    os.makedirs(OUT, exist_ok=True)
    base = vgrad(W, H, BG_TOP, BG_BOT)

    glow = Image.new("RGB", (W, H), (0, 0, 0))
    gd = ImageDraw.Draw(glow)
    blob(gd, W * 0.70, H * 0.62, 430, RED, max_a=232, power=2.4)
    blob(gd, W * 0.70, H * 0.62, 700, DEEP, max_a=170, power=1.2)
    blob(gd, W * 0.08, H * 0.95, 380, DEEP, max_a=120, power=1.4)
    glow = glow.filter(ImageFilter.GaussianBlur(150))
    img = Image.blend(base, glow, 0.82)

    rings = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    rd = ImageDraw.Draw(rings)
    cx, cy = W * 0.70, H * 0.62
    for r, a in [(150, 95), (196, 70), (248, 48), (306, 32), (372, 20), (448, 12)]:
        rd.ellipse([cx - r, cy - r, cx + r, cy + r], outline=RED_HI + (a,), width=1)
    for r, a in [(3, 255), (7, 120), (14, 45)]:
        rd.ellipse([cx - r, cy - r, cx + r, cy + r], fill=RED_HI + (a,))
    img = Image.alpha_composite(img.convert("RGBA"), rings).convert("RGB")

    vig = Image.new("L", (W, H), 0)
    ImageDraw.Draw(vig).ellipse([-W * 0.18, -H * 0.30, W * 1.18, H * 1.30], fill=255)
    vig = vig.filter(ImageFilter.GaussianBlur(180))
    img = Image.composite(img, Image.new("RGB", (W, H), (4, 2, 3)), vig)

    noise = Image.effect_noise((W, H), 10).convert("L")
    grain = Image.merge("RGB", [noise] * 3)
    img = Image.blend(img, grain, 0.065)

    path = os.path.join(OUT, "ember.png")
    img.save(path)
    print("обои:", path)


if __name__ == "__main__":
    main()

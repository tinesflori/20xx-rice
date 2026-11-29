#!/usr/bin/env python3
"""Генератор кадров VHS-оверлея (сканлайны, зерно, бегущая полоса)."""
import os
import random
from PIL import Image, ImageDraw, ImageFilter

W, H = 1366, 768
OUT = os.path.expanduser("~/.local/share/ember/cassette")
N = 4


def frame(idx):
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # сканлайны
    for y in range(0, H, 3):
        d.line([(0, y), (W, y)], fill=(0, 0, 0, 38))

    # зерно
    random.seed(idx + 1)
    noise = Image.effect_noise((W, H), 18).convert("L")
    grain = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    grain.putalpha(noise.point(lambda v: int(v * 0.055)))
    img = Image.alpha_composite(img, grain)
    d = ImageDraw.Draw(img)

    # бегущая полоса (трекинг)
    band_y = int(H * (0.15 + 0.25 * idx))
    d.rectangle([0, band_y, W, band_y + 26], fill=(255, 255, 255, 7))
    d.line([(0, band_y), (W, band_y)], fill=(255, 255, 255, 26))
    d.line([(0, band_y + 26), (W, band_y + 26)], fill=(0, 0, 0, 40))

    # редкие «царапины»
    random.seed(idx * 7 + 3)
    for _ in range(6):
        x = random.randint(0, W - 1)
        y0 = random.randint(0, H - 80)
        d.line([(x, y0), (x, y0 + random.randint(20, 80))],
               fill=(255, 255, 255, 14))

    # виньетка
    vig = Image.new("L", (W, H), 0)
    ImageDraw.Draw(vig).ellipse([-W * 0.15, -H * 0.22, W * 1.15, H * 1.22], fill=255)
    vig = vig.filter(ImageFilter.GaussianBlur(140))
    dark = Image.new("RGBA", (W, H), (0, 0, 0, 80))
    img = Image.composite(img, Image.alpha_composite(img, dark), vig)

    return img


def main():
    os.makedirs(OUT, exist_ok=True)
    for i in range(N):
        frame(i).save(os.path.join(OUT, f"frame{i}.png"))
    print("кадры:", OUT)


if __name__ == "__main__":
    main()

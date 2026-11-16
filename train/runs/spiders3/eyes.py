"""D-187: whether a berserk spider's eyes read brighter on a phone. Takes the frames film.js made of
the `eyes` scene (its camera in front of the spider, looking at its middle: the eyes near the frame's
middle) and measures a frame calm (at CALM s) and one hot (at HOT s): in the middle third across and
the middle eighth down, the brightest red (the most of R over a pixel, 0-255), how many pixels glow
red (R over 150 and over 1.6 times G and B) and what share of that box they are.
    python3 train/runs/spiders3/eyes.py FRAMES_DIR [CALM HOT]   (Pillow)
"""
import sys
from pathlib import Path
from PIL import Image

frames = Path(sys.argv[1])
calm_t = float(sys.argv[2]) if len(sys.argv) > 2 else 2.5
hot_t = float(sys.argv[3]) if len(sys.argv) > 3 else 7.0
times = [tuple(l.split()) for l in (frames / "times.txt").read_text().split("\n") if l.strip()]


def nearest(t):
    n, _ = min(times, key=lambda x: abs(float(x[1]) - t))
    return frames / f"f{int(n):04d}.png"


def measure(path):
    im = Image.open(path).convert("RGB")
    w, h = im.size
    box = im.crop((w // 3, h // 2 - h // 16, 2 * w // 3, h // 2 + h // 16))
    px = list(box.getdata())
    red = [p for p in px if p[0] > 150 and p[0] > 1.6 * p[1] and p[0] > 1.6 * p[2]]
    return max(p[0] for p in px), len(red), len(red) / len(px), im.size


for name, t in (("calm", calm_t), ("hot", hot_t)):
    path = nearest(t)
    top, n, share, size = measure(path)
    print(f"EYES {name} ({path.name} at {t} s, {size[0]}x{size[1]}): brightest red {top}, {n} pixels glowing red, {share * 100:.2f}% of the box")

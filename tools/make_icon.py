"""Draws assets/icon.png and assets/icon.ico: a peak on a spectrum analyser. Needs Pillow."""
from math import exp
from pathlib import Path

from PIL import Image, ImageDraw

S = 1024
OUT = Path(__file__).resolve().parent.parent / "assets"
INK, RED, PAPER = (20, 20, 20, 255), (208, 38, 28, 255), (255, 255, 255, 255)
im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(im)
d.rounded_rectangle((32, 32, S - 32, S - 32), 200, fill=PAPER, outline=INK, width=44)
y0, w = 720, 64
trace = [(x, y0 - 470 * exp(-(((x - 512) / 88) ** 2)) - 130 * exp(-(((abs(x - 512) - 250) / 45) ** 2)))
         for x in range(150, S - 149, 2)]
for x, y in trace:
    d.ellipse((x - w / 2, y - w / 2, x + w / 2, y + w / 2), fill=RED)
d.line(trace, fill=RED, width=w, joint="curve")
d.line((150, 850, S - 150, 850), fill=INK, width=44)
OUT.mkdir(exist_ok=True)
im.resize((256, 256), Image.LANCZOS).save(OUT / "icon.png")
im.save(OUT / "icon.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])

#!/usr/bin/env python3
"""Clip sintetic pentru probe: fiecare ecran are un buton cu text mare; la mijlocul ecranului se face un clic pe el.
Folosire: make-fixture.py DOSAR NUME Buton1 Buton2 ...   (scrie NUME.mp4 și NUME.evenimente.json)"""
import json, subprocess, sys, os
from PIL import Image, ImageDraw, ImageFont
d, name, *labels = sys.argv[1:]
os.makedirs(d, exist_ok=True)
font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 44)
ev = []
for i, lab in enumerate(labels):
    im = Image.new("RGB", (1280, 720), "white")
    g = ImageDraw.Draw(im)
    g.text((20, 20), "Meniu principal  Ajutor  Setari", fill="black", font=font)
    x, y = 100 + (i % 3) * 250, 200 + (i % 2) * 200
    g.text((x, y), lab, fill="black", font=font)
    im.save(f"{d}/{name}-{i}.png")
    ev.append({"t_ms": i * 2000 + 1000, "type": "click", "x": x + 12 * len(lab), "y": y + 25, "button": 1})
lst = "".join(f"file '{d}/{name}-{i}.png'\nduration 2\n" for i in range(len(labels)))
lst += f"file '{d}/{name}-{len(labels)-1}.png'\n"
open(f"{d}/{name}.txt", "w").write(lst)
subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "concat", "-safe", "0", "-i", f"{d}/{name}.txt", "-vf", "fps=10,format=yuv420p", f"{d}/{name}.mp4"], check=True)
json.dump(ev, open(f"{d}/{name}.evenimente.json", "w"))


import os, math, random
from PIL import Image, ImageDraw

out = "/workspace/GPhoto/public/mock"
os.makedirs(out, exist_ok=True)
random.seed(7)

palettes = [
    ((99,102,241),(34,211,238)),
    ((244,63,94),(251,146,60)),
    ((16,185,129),(132,204,22)),
    ((168,85,247),(59,130,246)),
    ((236,72,153),(219,39,119)),
    ((14,165,233),(45,212,191)),
    ((249,115,22),(234,179,8)),
    ((139,92,246),(236,72,153)),
]

def make(path, p, seed):
    w, h = 300, 400
    im = Image.new("RGB", (w, h))
    d = ImageDraw.Draw(im)
    c1, c2 = p
    for y in range(h):
        t = y / h
        d.line([(0, y), (w, y)], fill=tuple(int(c1[i] + (c2[i]-c1[i])*t) for i in range(3)))
    rnd = random.Random(seed)
    for i in range(6):
        cx, cy = rnd.randint(0, w), rnd.randint(0, h)
        r = rnd.randint(30, 110)
        overlay = Image.new("RGBA", (w, h), (0,0,0,0))
        od = ImageDraw.Draw(overlay)
        col = (255,255,255, rnd.randint(10, 40))
        od.ellipse([cx-r, cy-r, cx+r, cy+r], fill=col)
        im = Image.alpha_composite(im.convert("RGBA"), overlay).convert("RGB")
    im.save(path, quality=88)

for i in range(14):
    make(os.path.join(out, f"{i+1}.jpg"), palettes[i % len(palettes)], i)
print("generated", len(os.listdir(out)), "mock photos")

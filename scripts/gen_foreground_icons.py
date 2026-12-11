
from PIL import Image
import os
src = "/workspace/GPhoto/assets/app-icon-foreground.png"
base = "/workspace/GPhoto/src-tauri/native/android/res"
densities = {"mdpi": 108, "hdpi": 162, "xhdpi": 216, "xxhdpi": 324, "xxxhdpi": 432}
im = Image.open(src).convert("RGBA")
for name, size in densities.items():
    folder = os.path.join(base, "mipmap-" + name)
    os.makedirs(folder, exist_ok=True)
    out = im.resize((size, size), Image.LANCZOS)
    out.save(os.path.join(folder, "ic_launcher_foreground.png"))
    print(name, size, out.size)

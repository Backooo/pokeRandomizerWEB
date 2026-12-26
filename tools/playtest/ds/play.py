"""play.py <rom> <state-in> <state-out> <keys> [top|both]: keys like "a*5,down*3,w60,t100/150";
one screenshot per key group, the last 8 combined into strip.png (half size)."""
import sys
from nds import DS
from PIL import Image
rom, src, dst, keys = sys.argv[1:5]
rom = {"pt": "Platinum_Version-seed1.nds", "hg": "HeartGold_Version-seed1.nds", "dp": "Diamond_Version-seed1.nds"}.get(rom, rom)
screens = sys.argv[5] if len(sys.argv) > 5 else "both"
d = DS(rom, src if src != "-" else None)
names = []
for i, k in enumerate(keys.split(",")):
    k, _, n = k.partition("*")
    for _ in range(int(n or 1)):
        if k.startswith("w"):
            d.wait(int(k[1:]))
        elif k.startswith("export:"):
            d.emu.backup.export_file(k[7:])
        elif k.startswith("import:"):
            d.emu.backup.import_file(k[7:])
        elif k.startswith("t"):
            x, y = map(int, k[1:].split("/")); d.touch(x, y, gap=40)
        elif k.startswith("h"):  # hold a direction for a number of frames: hup/40
            key, frames = k[1:].split("/"); d.press(key, hold=int(frames), gap=10)
        else:
            d.press(k, hold=8, gap=40)
    p = f"p{i}.png"; d.shot(p); names.append(p)
d.save(dst)
ims = [Image.open(n) for n in names[-8:]]
h = 192 if screens == "top" else 384
w = Image.new("RGB", (266 * len(ims), h), "white")
for i, im in enumerate(ims):
    w.paste(im.crop((0, 0, 256, h)), (i * 266, 0))
w.resize((w.width // 2, h // 2)).save("strip.png")

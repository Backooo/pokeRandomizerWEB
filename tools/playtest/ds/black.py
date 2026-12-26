import sys
from nds import DS
from PIL import Image
step = sys.argv[1]
ROM = "Black-seed1.nds"


def strip(names, out="strip.png", scale=2):
    ims = [Image.open(n) for n in names]
    w = Image.new("RGB", (266 * len(ims), 384), "white")
    for i, im in enumerate(ims):
        w.paste(im, (i * 266, 0))
    w.resize((w.width // scale, w.height // scale)).save(out)


if step == "intro":
    d = DS(ROM, "Black_intro.dst")
    names = []
    for i in range(8):
        d.press("a", times=4, gap=40)
        n = f"b_i{i}.png"; d.shot(n); names.append(n)
    d.save("b_i.dst")
    strip(names)
if step == "intro2":
    d = DS(ROM, sys.argv[2])
    names = []
    for i in range(8):
        d.press("a", times=int(sys.argv[4]) if len(sys.argv) > 4 else 6, gap=40)
        n = f"b_j{i}.png"; d.shot(n); names.append(n)
    d.save(sys.argv[3])
    strip(names)
if step == "keys":
    # keys: a sequence like "down,down,a" ; one screenshot after each
    d = DS(ROM, sys.argv[2])
    names = []
    for i, k in enumerate(sys.argv[4].split(",")):
        if k.startswith("w"):
            d.wait(int(k[1:]))
        elif k.startswith("t"):
            x, y = map(int, k[1:].split("/")); d.touch(x, y, gap=60)
        else:
            d.press(k, hold=8, gap=40)
        n = f"b_k{i}.png"; d.shot(n); names.append(n)
    d.save(sys.argv[3])
    strip(names[-8:])

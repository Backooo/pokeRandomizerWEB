import sys
from nds import DS
from pt import Walker
src, dst, phase = sys.argv[1:4]
d = DS("HeartGold_Version-seed1.nds", src)
w = Walker(d)


def refind():
    for _ in range(6):
        try:
            return w.find()
        except RuntimeError:
            d.press("a", times=3, gap=20)
    raise RuntimeError("lost the player")


def go(x, z, talk=8):
    """Walks to (x, z), clearing dialogue (A) whenever blocked."""
    for attempt in range(talk):
        if w.go(x, z) == (x, z):
            return True
        d.press("b", times=1, gap=20); d.press("a", times=3, gap=30)
    print("stuck at", w.pos(), "wanted", (x, z))
    return False


w.addr = 0x22A2074
MAP = int(open("hg_map.txt").read(), 16) if __import__("os").path.exists("hg_map.txt") else 0
where = lambda: (d.u16(MAP), *w.pos())
print("start", where())

def through(direction, frames=30):
    """Holds a direction on a warp tile until the map changes."""
    before = w.pos()
    for _ in range(3):
        d.press(direction, hold=frames, gap=60)
        if abs(w.pos()[0] - before[0]) + abs(w.pos()[1] - before[1]) > 1:
            break
    d.wait(120)


if phase == "down":
    print(go(3, 4), where()); w.step("left"); through("left"); print("1F?", where())
if phase == "out":
    print(go(3, 9), where()); d.press("a", times=30, gap=30); print(go(3, 10), where())
    through("down"); print("town?", where())
if phase == "lab":
    for x, z in [(695, 398), (684, 398), (684, 394)]:
        print(go(x, z), where())
    w.step("up"); through("up"); print("lab?", where())
    d.press("a", times=40, gap=30); print("after talk", where())
if phase == "elm":
    print(go(6, 6), where()); d.press("up", hold=4, gap=20)
    d.press("a", times=60, gap=30); print("after elm", where())
if phase == "machine":
    for x, z in [(8, 6), (8, 5)]:
        print(go(x, z), where())
    d.press("up", hold=4, gap=20); d.press("a", gap=90); d.press("a", times=3, gap=60); d.wait(200)
d.save(dst); d.shot("last.png")
print("end", where())

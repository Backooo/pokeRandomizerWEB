import sys
from nds import DS
from pt import Walker
src, dst, phase = sys.argv[1:4]
d = DS("Diamond_Version-seed1.nds", src)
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
        d.press("b", times=4, gap=30)
    print("stuck at", w.pos(), "wanted", (x, z))
    return False


w.addr = 0x2291DAC
MAP = int(open("dp_map.txt").read(), 16) if __import__("os").path.exists("dp_map.txt") else 0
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
    print(go(8, 4), where()); w.step("right"); through("right"); print("1F?", where())
if phase == "out":
    if d.u16(MAP) == 415:
        print(go(8, 4), where()); w.step("right"); through("right")
    for _ in range(6):
        w.step("down")
    print(where()); d.press("a", times=20, gap=30); print(go(6, 9), where()); d.press("a", times=20, gap=30); print(go(6, 10), where())
    through("down"); d.press("a", times=10, gap=30); print("town?", where())
if phase == "exit":
    d.press("a", times=10, gap=30)
    for _ in range(4):
        through("down")
        if d.u16(MAP) != 414:
            break
        d.press("a", times=6, gap=30)
    print("town?", where())
if phase == "barry":
    for x, z in [(111, 886), (111, 877), (105, 877)]:
        print(go(x, z), where())
    w.step("up"); d.wait(60); print("door", where())
    d.press("a", times=30, gap=30); d.wait(120); print("after", where())
if phase == "enter":
    for _ in range(3):
        through("up"); print("now", where())
        if d.u16(MAP) != 411:
            break
        d.press("a", times=10, gap=30)
    d.press("a", times=20, gap=30); d.wait(200); print("after", where())
if phase == "up2f":
    d.press("b", times=6, gap=30)
    for x, z in [(5, 7), (2, 7), (2, 4)]:
        print(go(x, z), where())
    for dr in ["up", "left"]:
        through(dr); print(dr, where())
        if d.u16(MAP) != 412:
            break
    d.wait(60); d.press("a", times=30, gap=30); d.wait(200); print("after", where())
if phase == "stairs_up":
    through("right"); print("2F?", where())
    d.wait(60); d.press("a", times=30, gap=30); d.wait(200); print("after", where())
if phase == "to201":
    if d.u16(MAP) == 413:
        print(go(4, 4), where())
        for _ in range(3):
            d.press("left", hold=30, gap=60)
            if d.u16(MAP) != 413:
                break
        d.wait(120); print("1F", where())
    if d.u16(MAP) == 412:
        d.press("b", times=4, gap=30)
        for x, z in [(2, 9), (6, 9), (6, 10)]:
            print(go(x, z), where())
        for _ in range(3):
            through("down")
            if d.u16(MAP) != 412:
                break
            d.press("b", times=4, gap=30)
        print("out", where())
    d.press("a", times=20, gap=30); print("after thud?", where())
    for x, z in [(108, 877), (108, 868), (111, 868), (111, 858)]:
        print(go(x, z), where())
    w.step("up"); d.press("a", times=20, gap=30); print("route", where())
if phase == "lake":
    for x, z in [(81, 857), (81, 845)]:
        print(go(x, z), where())
if phase == "home":
    d.press("a", times=10, gap=30); print("now", where())
    for x, z in [(w.pos()[1] + 0, 857)] if False else []:
        pass
d.save(dst); d.shot("last.png")
print("end", where())

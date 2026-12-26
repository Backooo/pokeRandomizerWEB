import sys
from nds import DS
from pt import Walker
src, dst, phase = sys.argv[1:4]
d = DS("Platinum_Version-seed1.nds", src)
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


w.addr = 0x22A1A80  # the player's map object; stays put across warps
MAP = 0x227F440
where = lambda: (d.u16(MAP), *w.pos())
print("start", where())
if phase == "out":
    go(6, 9); w.step("down"); d.press("a", times=12, gap=30); d.wait(60)
    for _ in range(3):
        w.step("down"); d.wait(90)
    print("town?", w.pos())
if phase == "barry":
    for x, z in [(111, 886), (111, 877), (105, 877)]:
        print(go(x, z), w.pos())
    w.step("up"); d.wait(60); print("at door", w.pos())
    d.press("a", times=25, gap=30)
if phase == "north":
    go(111, 868); d.press("a", times=20, gap=30); print("north", w.pos())
    go(111, 858); w.step("up"); print("route", w.pos())

if phase == "barry2f":
    print(go(2, 4), w.pos()); w.step("up"); w.step("left"); d.wait(120); print("2F", w.pos())
    d.press("a", times=25, gap=30); d.wait(200); print("after scene", w.pos())


if phase == "leave_barry":
    print(go(3, 4), w.pos()); w.step("down"); w.step("right"); d.wait(120); print("1F?", w.pos())
    print(go(6, 9), w.pos()); w.step("down"); d.wait(60); w.step("down"); d.wait(120); print("town?", w.pos())
    d.press("a", times=20, gap=30); print("after thud", w.pos())

if phase == "stairs":
    print(go(4, 4), w.pos())
    for m in ["left", "left", "up", "left"]:
        w.step(m); d.wait(60); print(m, w.pos())

if phase == "to201":
    if d.u16(MAP) == 413:
        print(go(4, 4), where())
        for _ in range(3):
            d.press("left", hold=30, gap=60)
            if d.u16(MAP) != 413:
                break
        d.wait(120); print("down to", where())
    if d.u16(MAP) == 412:
        for _ in range(6):
            w.step("down")
        print(where()); print(go(6, 10), where())
        for _ in range(3):
            d.press("down", hold=30, gap=60)
            if d.u16(MAP) != 412:
                break
        d.wait(150); print("out", where())
    d.press("a", times=20, gap=30); print("after thud?", where())
    for x, z in [(108, 877), (108, 868), (111, 868), (111, 858)]:
        print(go(x, z), where())
    w.step("up"); print("route", where())

if phase == "case":
    print(w.step("left"), where()); d.press("left", hold=4, gap=20); d.press("a", gap=60)
    d.press("a", times=4, gap=60); d.wait(300)
d.save(dst); d.shot("last.png")
print("end", where())

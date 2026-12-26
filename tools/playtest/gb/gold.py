import sys
from gb import Game, screen_text, press_until
TILEMAP = 0xC3A0
ROM = "gold-seed1.gbc"
step = sys.argv[1]


def text(g):
    return screen_text(g, TILEMAP)


def show(g, n=6):
    print("\n".join(text(g).splitlines()[-n:]))


if step == "boot":
    g = Game(ROM)
    for i in range(8):
        g.wait(300); g.shot(f"c{i}.png")
    g.save("g_boot.state")
if step == "menu":
    g = Game(ROM, "g_boot.state")
    g.press("start", gap=200); g.shot("d0.png")
    g.press("start", gap=200); g.shot("d1.png")
    print(text(g))
    g.save("g_menu.state")


def advance(g, stop_words, limit=300, gap=30, log=True):
    """Presses A until one of stop_words is on screen; prints each new text box."""
    last = None
    for _ in range(limit):
        t = text(g)
        bottom = "\n".join(t.splitlines()[-6:])
        if bottom != last and log:
            print("|", " / ".join(l.strip("·� ") for l in t.splitlines() if l.strip("·� ")))
            last = bottom
        for w in stop_words:
            if w in t:
                return w
        g.press("a", gap=gap)
    raise RuntimeError("no stop word: " + repr(stop_words))


if step == "new":
    g = Game(ROM, "g_menu.state")
    print(advance(g, ["girl?"]))
    g.wait(120); show(g, 18)
    g.save("g_gender.state")
if step == "clock":
    g = Game(ROM, "g_gender.state")
    g.press("a", gap=60)
    w = advance(g, ["NAME", "What time", "TIME", "time"], limit=200)
    print("stop:", w); g.wait(60); show(g, 18); g.shot("e0.png")
    g.save("g_clock.state")
if step == "intro":
    g = Game(ROM, "g_clock.state")
    # confirm 10 o'clock, minutes, the yes/no questions; stop at the name menu
    for _ in range(40):
        t = text(g)
        if "NEW NAME" in t:
            break
        if "YES" in t:
            g.press("a", gap=40)  # cursor starts on YES
        g.press("a", gap=40)
    w = advance(g, ["NEW NAME"], limit=300)
    g.wait(60); show(g, 18)
    g.save("g_name.state")
if step == "name":
    g = Game(ROM, "g_name.state")
    g.press("down", gap=20); g.press("a", gap=60)
    advance(g, ["unfold"], limit=200, log=False)
    for _ in range(60):
        g.press("a", gap=30)
        if g.m(0xDA00) != 0 and not any(g.m(TILEMAP + i) == 0x79 for i in range(360)):
            break
    g.wait(300)
    print("map", g.m(0xDA00), g.m(0xDA01), "xy", g.m(0xDA03), g.m(0xDA02)); show(g, 6)
    g.shot("e1.png"); g.save("g_room.state")
import walk as W
W.Y, W.X, W.MAP = 0xDA02, 0xDA03, 0xDA01
W.HOLD = 3


def has_box(g):
    return any(g.m(TILEMAP + i) == 0x79 for i in range(360))


def talk_until_free(g, limit=300):
    """Presses A (and picks the default answer) until no text box is left and the player can move."""
    for _ in range(limit):
        if not has_box(g) and g.m(0xD8BA) == 0:
            g.wait(90)
            if not has_box(g) and g.m(0xD8BA) == 0:
                return
        g.press("a", gap=30)
    raise RuntimeError("still talking:\n" + text(g))


def where(g):
    return g.m(0xDA00), g.m(0xDA01), g.m(0xDA03), g.m(0xDA02)


if step == "downstairs":
    g = Game(ROM, "g_room.state")
    while W.step(g, "right"): pass
    while g.m(0xDA01) == 7 and W.step(g, "up"): pass
    g.wait(120)
    print("1F", where(g))
    talk_until_free(g)
    print("free", where(g)); g.shot("e2.png"); g.save("g_1f.state")
if step == "mom":
    g = Game(ROM, "g_1f.state")
    W.step(g, "right")
    for _ in range(4):
        if has_box(g) or g.m(0xD8BA):
            break
        W.step(g, "down")
    g.wait(60)
    print("after step", where(g), has_box(g), g.m(0xD8BA))
    talk_until_free(g, limit=400)
    print("free", where(g)); g.shot("e3.png"); g.save("g_mom.state")
if step == "out":
    g = Game(ROM, "g_mom.state")
    print("start", where(g))
    for d in ["left", "left", "down", "down", "down", "down"]:
        W.step(g, d)
        if g.m(0xDA01) != 6:
            break
    g.wait(120); print("now", where(g)); g.shot("e4.png"); g.save("g_out.state")
if step == "out2":
    g = Game(ROM, "g_out.state")
    W.step(g, "left"); print(where(g))
    for _ in range(3):
        g.pb.button("down", 10); g.wait(40)
    g.wait(120); print("now", where(g)); g.shot("e4.png"); g.save("g_town.state")
if step == "lab":
    g = Game(ROM, "g_town.state")
    for d in "LLLLLLLUUU":
        ok = W.step(g, {"L": "left", "U": "up", "D": "down", "R": "right"}[d])
        print(d, ok, where(g))
        if g.m(0xDA01) != 4:
            break
    g.wait(120); print("now", where(g)); g.shot("e5.png"); g.save("g_lab.state")
if step == "lab2":
    g = Game(ROM, "g_lab.state")
    for d in "RUU":
        ok = W.step(g, {"L": "left", "U": "up", "D": "down", "R": "right"}[d]); print(d, ok, where(g))
        if g.m(0xDA01) != 4:
            break
    g.wait(200); print("now", where(g)); g.shot("e5.png"); g.save("g_lab.state")
if step == "elm":
    g = Game(ROM, "g_lab.state")
    talk_until_free(g, limit=500)
    print("free", where(g)); g.shot("e6.png"); g.save("g_elm.state")
if step == "elm2":
    g = Game(ROM, "g_lab.state")
    g.wait(200)
    try:
        advance(g, ["choose", "pick", "PICK"], limit=250)
    except RuntimeError as e:
        print(e)
    talk_until_free(g, limit=200)
    print("free", where(g)); g.shot("e6.png"); g.save("g_elm.state")
if step == "ball":
    g = Game(ROM, "g_elm.state")
    W.step(g, "right"); W.step(g, "right"); print(where(g))
    g.pb.button("up", 3); g.wait(30)
    g.press("a", gap=60)
    for i in range(8):
        t = text(g)
        print(f"--- {i}\n" + "\n".join(t.splitlines()[-5:]))
        g.shot(f"f{i}.png")
        if "YES" in t:
            break
        g.press("a", gap=60)
    g.save("g_ball.state")
if step == "take":
    g = Game(ROM, "g_ball.state")
    g.press("a", gap=60)
    for _ in range(300):
        t = text(g)
        if "YES" in t and "nickname" in t.replace("\n", " ").lower():
            g.press("down", gap=20)
        if not has_box(g) and g.m(0xD8BA) == 0:
            g.wait(120)
            if not has_box(g) and g.m(0xD8BA) == 0:
                break
        if "YES" in t and "nick" not in t.lower():
            pass
        g.press("a", gap=30)
    n = g.m(0xDA22)
    print("party", n, [g.m(0xDA23 + i) for i in range(n + 1)], "level", g.m(0xDA2A + 0x1F), "hp", g.m(0xDA4C) * 256 + g.m(0xDA4D), "at", where(g))
    g.shot("f9.png"); g.save("g_took.state")
if step == "leave":
    g = Game(ROM, "g_took2.state")
    for _ in range(30):
        if g.m(0xDA01) != 5:
            break
        if has_box(g) or g.m(0xD8BA):
            talk_until_free(g, limit=300); continue
        _, _, x, y = where(g)
        if y < 11 and not W.step(g, "down"):
            W.step(g, "left" if x > 4 else "right")
        elif y >= 11:
            W.step(g, "down")
    g.wait(120); talk_until_free(g)
    print("out", where(g)); g.shot("g0.png"); g.save("g_town2.state")
if step == "probe":
    g = Game(ROM, "g_took.state")
    print(where(g), "box", has_box(g), "joy", g.m(0xD8BA))
    for d in ["down", "down", "left", "down"]:
        ok = W.step(g, d); g.wait(30)
        print(d, ok, where(g), "box", has_box(g), "joy", g.m(0xD8BA))
    show(g); g.shot("g0.png")
if step == "nick":
    g = Game(ROM, "g_took.state")
    g.press("start", gap=30); g.press("a", gap=120)
    talk_until_free(g, limit=400)
    n = g.m(0xDA22)
    nick = "".join({0x80 + i: chr(65 + i) for i in range(26)}.get(g.m(0xDE41 + i), ".") for i in range(6))
    print("party", [g.m(0xDA23 + i) for i in range(n)], nick, where(g)); g.shot("g0.png"); g.save("g_took2.state")
if step == "west":
    g = Game(ROM, "g_town2.state")
    trail = []
    for _ in range(60):
        if g.m(0xDA01) != 4:
            break
        if has_box(g) or g.m(0xD8BA):
            talk_until_free(g); continue
        if not W.step(g, "left"):
            W.step(g, "down")
        trail.append(where(g)[2:])
    g.wait(120); print(trail[-10:], "now", where(g)); g.shot("g1.png"); g.save("g_r29.state")
if step == "wild":
    import random
    g = Game(ROM, "g_r29.state")
    rng = random.Random(3)
    rom = open(ROM, "rb").read()
    chars = {0x7F: " ", 0x50: ""} | {0x80 + i: chr(65 + i) for i in range(26)} | {0xE8: "."}
    NAMES = 0x53384  # Crystal (U) PokemonNamesOffset
    name = lambda s: "".join(chars.get(b, "?") for b in rom[NAMES + (s - 1) * 10:NAMES + s * 10]).strip()
    print("hour", g.m(0xD4B7) if False else "", "time-of-day", g.m(0xD269))
    seen = []
    for i in range(4000):
        if len(seen) >= 12:
            break
        if g.m(0xD22D) == 1:
            g.wait(300)
            seen.append((name(g.m(0xD206)), g.m(0xD213)))
            if len(seen) == 1:
                g.shot("wild_c.png")
            for _ in range(80):
                if g.m(0xD22D) == 0:
                    break
                g.press("down", gap=8); g.press("right", gap=8); g.press("a", gap=40)
            g.wait(150)
            continue
        if has_box(g):
            g.press("b", gap=20); continue
        m = g.m(0xDA01)
        if m != 3:
            W.step(g, "left" if m == 4 else "right"); continue
        x = g.m(0xDA03)
        W.step(g, rng.choice(["left", "right", "up", "down"] + (["right"] if x < 45 else [])))
    print("now", where(g))
    for s in seen:
        print(s)
    g.save("g_wild.state")
if step == "makesave":
    import shutil
    g = Game(ROM, "g_wild.state")
    g.wait(200)
    mem = g.pb.memory
    mem[0xDA22] = 2
    mem[0xDCD9] = mem[0xDA23]; mem[0xDCDA] = 0xFF
    for i in range(48):
        mem[0xDA2A + 48 + i] = mem[0xDA2A + i]
    mem[0xDA2A + 48 + 0x22] = 0; mem[0xDA2A + 48 + 0x23] = 0
    for i in range(11):
        mem[0xDDFF + 11 + i] = mem[0xDDFF + i]
        mem[0xDE41 + 11 + i] = mem[0xDE41 + i]
    print("money", [mem[0xD84E + i] for i in range(3)])
    g.press("start", gap=40)
    for _ in range(8):
        if ">SAVE" in text(g):
            break
        g.press("down", gap=12)
    g.press("a", gap=60)
    for _ in range(60):
        if "YES" in text(g):
            break
        g.wait(20)
    g.press("a", gap=60)
    for _ in range(40):
        if "saved" in text(g):
            break
        g.wait(30)
    print("saved:", "saved" in text(g)); show(g, 5)
    g.wait(200)
    g.pb.stop(save=True)
    shutil.copy(ROM + ".ram", "crystal-real.sav")
if step == "continue":
    g = Game(ROM, ram=sys.argv[2])
    g.wait(2400); g.press("start", gap=200); g.press("start", gap=200)
    print("\n".join(l for l in text(g).splitlines() if l.strip("·� ")))
    g.press("a", gap=200); g.wait(100)
    print("\n".join(l for l in text(g).splitlines() if l.strip("·� ")))
    g.press("a", gap=200); g.wait(300)
    mem = g.pb.memory
    n = mem[0xDA22]
    print("map", where(g), "party", n, [mem[0xDA23 + i] for i in range(n + 1)], "hp", mem[0xDA4C] * 256 + mem[0xDA4D])
    print("money", mem[0xD84E] << 16 | mem[0xD84F] << 8 | mem[0xD850])
    box = [mem[1, 0xAD10 + i] for i in range(4)]
    print("box (SRAM bank 1)", box, "level", mem[1, 0xAD10 + 22 + 0x1F], "box mon species", mem[1, 0xAD10 + 22])
    g.shot("h0.png")
if step == "gnew":
    g = Game(ROM, "g_menu.state")
    g.press("a", gap=120)
    last = None
    for _ in range(400):
        t = text(g)
        lines = [l.strip("·� ") for l in t.splitlines() if l.strip("·� ")]
        if lines != last:
            print("|", " / ".join(lines)); last = lines
        if "NEW NAME" in t:
            break
        g.press("a", gap=40)
    g.save("g_name.state")
if step == "gball":
    g = Game(ROM, "g_elm.state")
    x = int(sys.argv[2])
    for d in ["down", "down"] + ["right"] * (x - 4):
        W.step(g, d)
    print(where(g))
    g.pb.button("up", 3); g.wait(30)
    g.press("a", gap=60)
    for i in range(8):
        t = text(g)
        print(f"--- {i}\n" + "\n".join(t.splitlines()[-5:]))
        g.shot(f"gb{x}_{i}.png")
        if "YES" in t:
            break
        g.press("a", gap=60)
    g.save(f"g_ball{x}.state")

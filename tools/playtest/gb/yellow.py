import sys
import walk
walk.Y, walk.X, walk.MAP = 0xD360, 0xD361, 0xD35D
walk.HOLD = 3
from gb import Game, screen_text, press_until
TILEMAP, CUR_MAP = 0xC3A0, 0xD35D
step = sys.argv[1]

if step == "boot":
    g = Game("yellow-seed1.gb")
    for i in range(12):
        g.wait(300)
        if "NEW GAME" in screen_text(g, TILEMAP):
            break
        g.press("start", gap=120)
    print(screen_text(g, TILEMAP))
    g.press("a", gap=120)
    g.save("y_oak_speech.state")
if step == "names":
    g = Game("yellow-seed1.gb", "y_oak_speech.state")
    text = lambda: screen_text(g, TILEMAP)
    press_until(g, text, "NEW NAME")
    g.press("down"); g.press("a")
    press_until(g, text, "NEW NAME")
    g.press("down"); g.press("a")
    press_until(g, text, "unfold")
    for _ in range(40):
        g.press("a", gap=30)
        if g.m(TILEMAP + 12 * 20) != 0x79:
            break
    g.wait(400)
    print("map", g.m(CUR_MAP), "y", g.m(0xD360), "x", g.m(0xD361))
    print(text())
    g.shot("y_bedroom.png"); g.save("y_bedroom.state")
if step == "pc":
    g = Game("yellow-seed1.gb", "y_bedroom.state")
    count = g.m(0xD539)
    print("PC items:", count, [(hex(g.m(0xD53A + 2 * i)), g.m(0xD53B + 2 * i)) for i in range(count)])
if step == "leave":
    from walk import walk, pos
    g = Game("yellow-seed1.gb", "y_bedroom.state")
    print(walk(g, sys.argv[2] if len(sys.argv) > 2 else "RRUURRUUU"))
    g.wait(60); print("after stairs", pos(g))
    g.shot("y_house1f.png"); g.save("y_house1f.state")
if step == "outside":
    from walk import walk, pos
    g = Game("yellow-seed1.gb", "y_house1f.state")
    try:
        print(walk(g, "DDDDDLLLLD"))
    except RuntimeError as e:
        print(e)
    for _ in range(3):
        g.pb.button("down", 10); g.wait(40)
    g.wait(60); print("outside", pos(g))
    g.shot("y_pallet.png"); g.save("y_pallet.state")
if step == "oak":
    from walk import walk, pos
    g = Game("yellow-seed1.gb", "y_pallet.state")
    text = lambda: screen_text(g, TILEMAP)
    try:
        print(walk(g, "RRRRRUUUUUUU"))
    except RuntimeError as e:
        print(e)
    # Oak stops us and walks us into his lab; click through until we can move there
    for i in range(400):
        g.press("a", gap=20)
        if g.m(CUR_MAP) == 40 and g.m(0xCD6B) == 0 and g.m(TILEMAP + 12 * 20) != 0x79:
            break
    g.wait(120)
    print("now", pos(g)); print(text())
    g.shot("y_lab.png"); g.save("y_lab.state")
if step == "lab":
    from walk import walk, pos
    g = Game("yellow-seed1.gb", "y_lab.state")
    text = lambda: screen_text(g, TILEMAP)
    has_box = lambda: any(g.m(TILEMAP + i) == 0x79 for i in range(360))
    for i in range(400):
        g.press("a", gap=20)
        if g.m(0xCD6B) == 0 and not has_box():
            g.wait(60)
            if g.m(0xCD6B) == 0 and not has_box():
                break
    print("free at", pos(g)); print(text())
    g.shot("y_lab_free.png"); g.save("y_lab_free.state")
if step == "ball":
    from walk import walk, pos
    g = Game("yellow-seed1.gb", "y_lab_free.state")
    text = lambda: screen_text(g, TILEMAP)
    print(walk(g, "DR"))
    g.pb.button("up", 4); g.wait(20)
    g.press("a", gap=60); g.wait(60); g.shot("y_b0.png")
    shots = ["y_b0.png"]
    for i in range(1, 6):
        g.press("a", gap=60); g.wait(30); n = f"b{i}.png"; g.shot(n); shots.append(n)
        print(f"--- {n}\n" + "\n".join(text().splitlines()[12:]))
    g.save("y_ball.state")
if step == "take":
    from walk import walk, pos
    g = Game("yellow-seed1.gb", "y_ball.state")
    text = lambda: screen_text(g, TILEMAP)
    press_until(g, text, "nickname", gap=30)
    press_until(g, text, "NO", button="b", limit=5, gap=30) if "NO" not in text() else None
    g.press("down"); g.press("a", gap=40)
    has_box = lambda: any(g.m(TILEMAP + i) == 0x79 for i in range(360))
    for i in range(200):
        if g.m(0xCD6B) == 0 and not has_box():
            g.wait(90)
            if g.m(0xCD6B) == 0 and not has_box():
                break
        g.press("a", gap=30)
    count = g.m(0xD162)
    print("party", count, [hex(g.m(0xD163 + i)) for i in range(count)], "at", pos(g))
    g.shot("y_took.png"); g.save("y_took.state")
if step == "rival":
    from walk import walk, pos, step as one
    g = Game("yellow-seed1.gb", "y_took.state")
    text = lambda: screen_text(g, TILEMAP)
    for d in "DDD":
        one(g, {"D": "down"}[d])
    for i in range(300):
        if g.m(0xD056) != 0:
            break
        g.press("a", gap=30)
    g.wait(400)
    count = g.m(0xD89B)
    print("in battle", g.m(0xD056), "enemy party", [hex(g.m(0xD89C + i)) for i in range(count)], "active", hex(g.m(0xCFE4)))
    g.shot("y_rival.png"); g.save("y_rival.state")
if step == "rival2":
    from walk import pos, step as one
    g = Game("yellow-seed1.gb", "y_rival.state")
    print("at", pos(g))
    for d in ["left", "down", "down"]:
        print(one(g, d), pos(g))
        g.wait(60)
        if g.m(0xCD6B) != 0 or any(g.m(TILEMAP + i) == 0x79 for i in range(360)):
            print("event!"); break
    for i in range(300):
        if g.m(0xD056) != 0:
            break
        g.press("a", gap=30)
    g.wait(400)
    count = g.m(0xD89B)
    print("in battle", g.m(0xD056), "enemy party", [hex(g.m(0xD89C + i)) for i in range(count)], "active", hex(g.m(0xCFE4)))
    g.shot("y_rival.png"); g.save("y_rival_battle.state")
if step == "probe":
    from walk import pos
    g = Game("yellow-seed1.gb", "y_rival.state")
    print("at", pos(g), "joyignore", hex(g.m(0xCD6B)), "facing", hex(g.m(0xC109)))
    for d in ["left", "right", "up", "down"]:
        g.pb.button(d, 10); g.wait(30); print(d, pos(g))
    g.shot("y_probe.png")
if step == "battle":
    g = Game("yellow-seed1.gb", "y_rival_battle.state")
    g.press("a", times=4, gap=60); g.wait(200); g.shot("y_battle.png")
if step == "fight":
    from walk import pos
    g = Game("yellow-seed1.gb", "y_rival_battle.state")
    has_box = lambda: any(g.m(TILEMAP + i) == 0x79 for i in range(360))
    for i in range(600):
        g.press("a", gap=30)
        if g.m(0xD056) == 0 and g.m(0xCD6B) == 0 and not has_box():
            g.wait(120)
            if g.m(0xCD6B) == 0 and not has_box():
                break
    print("after battle at", pos(g), "party hp", g.m(0xD16B) * 256 + g.m(0xD16C))
    g.shot("y_after_rival.png"); g.save("y_after_rival.state")
if step == "route1":
    from walk import pos, step as one
    g = Game("yellow-seed1.gb", "y_after_rival.state")
    for i in range(8):
        one(g, "down")
        if g.m(CUR_MAP) == 0:
            break
    g.wait(60); print("pallet", pos(g))
    m, x, y = pos(g)
    while x > 10 and one(g, "left"):
        x = pos(g)[1]
    while g.m(CUR_MAP) == 0 and one(g, "up"):
        pass
    print("stopped at", pos(g))
    g.shot("y_r1.png"); g.save("y_route1.state")
if step == "route1b":
    from walk import pos, step as one
    g = Game("yellow-seed1.gb", "y_route1.state")
    trail = []
    for i in range(80):
        if g.m(CUR_MAP) != 0:
            break
        m, x, y = pos(g)
        if y <= 1 and x != 10 and x != 11:
            moved = one(g, "right" if x < 10 else "left")
        else:
            moved = one(g, "up")
        if not moved:
            moved = one(g, "left") or one(g, "right")
        trail.append(pos(g)[1:])
    print("trail", trail[-12:], "now", pos(g))
    g.wait(60); g.shot("y_r1b.png"); g.save("y_route1b.state")
if step == "route1c":
    from walk import pos, head
    g = Game("yellow-seed1.gb", "y_route1.state")
    print(head(g, "U", target_x=10, until=lambda: g.m(CUR_MAP) != 0), pos(g))
    g.wait(60); g.shot("y_r1c.png"); g.save("y_route1c.state")
if step == "wild":
    from walk import pos, step as one, free_blocks
    import random
    g = Game("yellow-seed1.gb", "y_route1c.state")
    rng = random.Random(5)
    rom = open("yellow-seed1.gb", "rb").read()
    chars = {0x7F: " ", 0x50: ""} | {0x80 + i: chr(65 + i) for i in range(26)}
    name = lambda s: "".join(chars.get(b, "?") for b in rom[0x1C21E + (s - 1) * 10:0x1C21E + s * 10]).strip()
    seen = []
    has_box = lambda: any(g.m(TILEMAP + i) == 0x79 for i in range(360))
    for i in range(3000):
        if len(seen) >= 12:
            break
        if g.m(0xD056) == 1:
            g.wait(300)
            seen.append((name(g.m(0xCFD8)), g.m(0xCFF3)))
            if len(seen) == 1:
                g.press("a", times=3, gap=60); g.shot("y_wild1.png")
            # run: FIGHT -> RUN is down + right
            for _ in range(60):
                if g.m(0xD056) == 0:
                    break
                g.press("down", gap=8); g.press("right", gap=8); g.press("a", gap=40)
            g.wait(120)
            continue
        if has_box():
            g.press("b", gap=20); continue
        one(g, rng.choice(["up", "down", "up", "down", "left", "right"]))
        if g.m(CUR_MAP) != 12:
            one(g, "up")
    print("map", pos(g))
    for s in seen:
        print(s)
    g.save("y_wild.state")
if step == "makesave":
    import shutil
    g = Game("yellow-seed1.gb", "y_wild.state")
    text = lambda: screen_text(g, TILEMAP)
    mem = g.pb.memory
    # a second party member: a copy of the first, fainted
    mem[0xD162] = 2
    mem[0xD165] = mem[0xD163]; mem[0xD166] = 0xFF
    for i in range(44):
        mem[0xD16B + 44 + i] = mem[0xD16B + i]
    mem[0xD16B + 44 + 1] = 0; mem[0xD16B + 44 + 2] = 0
    for i in range(11):
        mem[0xD273 + 11 + i] = mem[0xD273 + i]
        mem[0xD2B5 + 11 + i] = mem[0xD2B5 + i]
    print("money", [hex(mem[0xD347 + i]) for i in range(3)], "level", mem[0xD18C])
    g.press("start", gap=40)
    print(text())
    g.press("down", times=3, gap=12); g.press("a", gap=60)
    for _ in range(60):
        if "YES" in text():
            break
        g.wait(20)
    print(text().splitlines()[-6:])
    g.press("a", gap=60)
    press_until(g, text, "saved", button="b", limit=40, gap=60)
    g.wait(200)
    print("saved:", "saved" in text())
    g.pb.stop(save=True)
    shutil.copy("yellow-seed1.gb.ram", "red-real.sav")
if step == "continue":
    from walk import pos
    g = Game("yellow-seed1.gb", ram=sys.argv[2])
    text = lambda: screen_text(g, TILEMAP)
    g.wait(1700); g.press("start", gap=120)
    print("\n".join(text().splitlines()[:6]))
    g.press("a", gap=120); g.press("a", gap=200); g.wait(200)
    mem = g.pb.memory
    print("map", pos(g), "party", mem[0xD162], [hex(mem[0xD163 + i]) for i in range(mem[0xD162] + 1)],
          "hp", mem[0xD16B] * 256 + mem[0xD16C])
    n = mem[0xDA80]
    print("box", mem[0xD5A0] & 0x7F, "count", n, [hex(mem[0xDA81 + i]) for i in range(n + 1)],
          "box level", mem[0xDA96 + 3] if n else None, "hp", (mem[0xDA97] * 256 + mem[0xDA98]) if n else None)
    print("money", "".join(f"{mem[0xD347 + i]:02x}" for i in range(3)))
    g.press("a", gap=200); g.wait(200); g.shot("y_continued.png")
    g.press("start", gap=60); g.press("down", times=2, gap=12); g.press("a", gap=120); g.shot("y_trainer_card.png")

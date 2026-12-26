"""From a ball prompt: take the starter, fight the rival, walk to Route 1 and log wild Pokémon."""
import sys
from fr import FR, ENEMY

rom, state = sys.argv[1], sys.argv[2]
g = FR(rom, state)
for i in range(120):
    t = g.text()
    if "nickname" in t.lower() and t.endswith("?"):
        g.wait(30); g.press("b", gap=60); continue
    g.press("a", gap=30)
print("party", g.party(), "rival text:", [s for s in g.text().split("//") if "received" in s])
g.press("a", times=40, gap=30); g.press("b", times=4, gap=30)
g.walk("DD")
for _ in range(5):
    if g.pos()[2] <= 7 or not g.step("left"):
        break
g.step("down")
print("trigger row", g.pos())
seen = []
for i in range(300):
    s = g.mon_species(ENEMY)
    if s and s not in seen:
        seen.append(s); print("rival sends", s, "Lv", g.u8(ENEMY + 84))
    g.press("a", gap=20)
    if g.party()[0][1] > 5:
        break
g.press("b", times=60, gap=20)
print("after battle", g.pos(), g.party())
for _ in range(5):
    if g.pos()[2] <= 6 or not g.step("left"):
        break
print(g.walk("DDD")); g.hold("down", 20); g.wait(150); print("pallet", g.pos())
print(g.walk("LLLLL"))
for _ in range(14):
    if not g.step("up"):
        break
print(g.walk("DRR")); g.step("up")
g.press("a", times=30, gap=30); g.press("b", times=4, gap=30)
for _ in range(8):
    g.step("up")
print("route", g.pos())
g.write(0x02022B4C, b"\0\0\0\0"); g.write(ENEMY, b"\0" * 8)
found = []
for i in range(800):
    g.step("up" if (i // 3) % 2 == 0 else "down", tries=1)
    s = g.mon_species(ENEMY)
    if s and g.read(0x02022B4C, 4) != b"\0\0\0\0":
        g.wait(240)
        found.append((s, g.u8(ENEMY + 84)))
        for _ in range(4):
            g.press("down", gap=20); g.press("right", gap=20); g.press("a", gap=60); g.press("b", times=4, gap=40)
        g.wait(200)
        g.write(0x02022B4C, b"\0\0\0\0"); g.write(ENEMY, b"\0" * 8)
        if len(found) >= 4:
            break
print("wild", found)
sb1 = g.u32(0x03005008)
print("pc", [(g.u16(sb1 + 0x298 + 4 * i), g.u16(sb1 + 0x29A + 4 * i)) for i in range(2)])

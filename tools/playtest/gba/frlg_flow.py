"""Plays FireRed/LeafGreen from boot into Oak's lab (choose-a-ball prompt)."""
import sys
from fr import FR

rom, out = sys.argv[1], sys.argv[2]
g = FR(rom)
g.wait(600)
g.press("start", gap=200); g.press("start", gap=200); g.press("a", gap=200)
for _ in range(4):
    g.press("a", times=3, gap=30); g.wait(60)
for _ in range(5):
    g.press("a", times=3, gap=30); g.wait(60)
for n in (15, 15, 15, 10):
    g.press("a", times=n, gap=30)
for _ in range(5):
    g.press("a", times=15, gap=30)
g.wait(300)
print("room", g.pos())
g.press("b", times=3, gap=30)
print(g.walk("RRRUU")); g.step("right"); print(g.walk("UU")); g.step("right"); g.hold("left", 30); g.wait(90)
print("1F", g.pos())
g.wait(60)
print(g.walk("DDDDDLLLLL")); g.step("down"); g.step("left"); g.hold("down", 20); g.wait(100)
print("town", g.pos())
print(g.walk("RRRRUUUUUUU"))
g.press("b", times=3, gap=30)
print(g.walk("RR")); print(g.walk("UU"))
g.talk("yourself?", limit=400, log=False)
print("lab", g.pos(), g.text()[-40:])
g.save(out)

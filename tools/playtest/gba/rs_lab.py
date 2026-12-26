"""From the Birch battle (RSE): win, get through the lab, walk back to the Route 101 grass."""
import sys
from g3 import G3

game, rom, state, out = sys.argv[1:5]
g = G3(game, rom, state)
g.wait(2)
for i in range(int(sys.argv[5]) if len(sys.argv) > 5 else 160):
    t = g.text()
    if "nickname" in t.lower() and t.rstrip().endswith("?"):
        g.wait(30); g.press("b", gap=60); continue
    g.press("a", gap=30)
g.press("b", times=6, gap=30)
print("lab", g.pos(), g.party())
print(g.walk("R"), g.walk("DDDDDDD")); g.hold("down", 20); g.wait(200)
print(g.walk("RRR"), g.walk("UUUUUUUUUUUUUUUU"), g.walk("UUUU"))
for d in ("left", "left", "up", "up", "right", "down"):
    g.hold(d, 30); g.wait(20)
print("grass", g.pos())
g.save(out)

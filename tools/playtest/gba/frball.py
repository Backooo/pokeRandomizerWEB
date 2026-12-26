import sys
from fr import FR
g = FR(sys.argv[2] if len(sys.argv) > 2 else "fr-seed1.gba", sys.argv[3] if len(sys.argv) > 3 else "fr_lab.state")
for _ in range(30):
    if "yourself?" in g.text():
        break
    g.press("a", gap=30)
g.press("b", times=14, gap=40)
g.wait(60)
x = int(sys.argv[1])
print(g.walk("D" + "R" * (x - 6)))
g.hold("up", 6); g.wait(30)
old = g.text()
g.press("a", gap=60)
for i in range(10):
    g.wait(60)
    t = g.text()
    g.shot(f"b{x}_{i}.png")
    if t != old and t.endswith("?"):
        g.wait(60); g.shot(f"b{x}_last.png")
        break
    g.press("a", gap=30)
print(x, "|", g.text())
g.save(f"{sys.argv[4] if len(sys.argv) > 4 else 'fr'}_ball{x}.state")

"""From a state on a route: walk back and forth in grass, note every wild species and level, run."""
import sys
from g3 import G3

game, rom, state, n = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
moves = sys.argv[5] if len(sys.argv) > 5 else "UD"
names = {"U": "up", "D": "down", "L": "left", "R": "right"}
g = G3(game, rom, state)
g.wait(5)
g.clear_battle()
found = []
for i in range(1500):
    g.step(names[moves[(i // 2) % len(moves)]], tries=1)
    if g.enemy_species()[0]:
        g.wait(240)
        found.append(g.enemy_species())
        for _ in range(4):
            g.press("down", gap=20); g.press("right", gap=20); g.press("a", gap=60); g.press("b", times=4, gap=40)
        g.wait(200)
        g.clear_battle()
        if len(found) >= n:
            break
print("wild", found, g.pos())
g.shot("wild.png")

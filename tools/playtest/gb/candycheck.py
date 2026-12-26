import sys
from gb import Game
rom, ram, count_at = sys.argv[1], sys.argv[2], int(sys.argv[3], 16)
g = Game(rom, ram=ram)
g.wait(600)
for _ in range(6):
    g.press("start", gap=90)
for _ in range(6):
    g.press("a", gap=120)
g.wait(300)
n = g.m(count_at)
print("PC items:", n, [hex(g.m(count_at + 1 + i)) for i in range(2 * n + 1)])
g.shot("candy.png")

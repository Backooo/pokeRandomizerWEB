"""Turns party slot 0 into a Mew at the start of a battle (state) and prints the battle messages."""
import sys
from g3 import G3
from gba import ORDER


def make_mew(g, p):
    personality, ot = g.u32(p), g.u32(p + 4)
    key = personality ^ ot
    words = [int.from_bytes(g.read(p + 32 + i, 4), "little") ^ key for i in range(0, 48, 4)]
    plain = bytearray(b"".join(w.to_bytes(4, "little") for w in words))
    growth = ORDER[personality % 24].index("G") * 12
    plain[growth:growth + 2] = (151).to_bytes(2, "little")
    checksum = sum(int.from_bytes(plain[i:i + 2], "little") for i in range(0, 48, 2)) & 0xFFFF
    enc = b"".join((int.from_bytes(plain[i:i + 4], "little") ^ key).to_bytes(4, "little") for i in range(0, 48, 4))
    g.write(p + 28, checksum.to_bytes(2, "little"))
    g.write(p + 32, enc)


game, rom, state = sys.argv[1:4]
g = G3(game, rom, state)
g.wait(10)
make_mew(g, g.a["party"])
print("party", g.party())
seen = None
for turn in range(50):
    t = g.battle_text()
    if t != seen:
        print("|", t[:80]); seen = t
    g.press("a", gap=40)

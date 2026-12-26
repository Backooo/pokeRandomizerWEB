"""Turns party slot 0 into a Mew and fights a Route 1 battle; prints every battle message."""
import sys
from fr import FR, PARTY, decode
from gba import ORDER

BATTLE_TEXT, OUTCOME = 0x0202298C, 0x02023E8A


def make_mew(g):
    p = PARTY
    personality, ot = g.u32(p), g.u32(p + 4)
    key = personality ^ ot
    data = bytearray(g.read(p + 32, 48))
    words = [int.from_bytes(data[i:i + 4], "little") ^ key for i in range(0, 48, 4)]
    plain = b"".join(w.to_bytes(4, "little") for w in words)
    growth = ORDER[personality % 24].index("G") * 12
    plain = bytearray(plain)
    plain[growth:growth + 2] = (151).to_bytes(2, "little")
    checksum = sum(int.from_bytes(plain[i:i + 2], "little") for i in range(0, 48, 2)) & 0xFFFF
    enc = b"".join((int.from_bytes(plain[i:i + 4], "little") ^ key).to_bytes(4, "little") for i in range(0, 48, 4))
    g.write(p + 28, checksum.to_bytes(2, "little"))
    g.write(p + 32, enc)


g = FR(sys.argv[1], "fr_r1c.state")
g.wait(10)
make_mew(g)
print("party", g.party())
for i in range(600):
    g.step("up" if (i // 3) % 2 == 0 else "down", tries=1)
    if g.u8(OUTCOME) == 0 and g.read(0x02022B4C, 4) != b"\0\0\0\0" and g.text_battle if False else False:
        break
    if g.u32(0x02022B4C) & 0xFFFF and "Wild" in decode(g.read(BATTLE_TEXT, 120)):
        break
print("battle:", decode(g.read(BATTLE_TEXT, 120)))
seen = None
for turn in range(60):
    t = decode(g.read(BATTLE_TEXT, 120))
    if t != seen:
        print("|", t); seen = t
    if g.u8(OUTCOME):
        break
    g.press("a", gap=40)
g.shot("mew.png")

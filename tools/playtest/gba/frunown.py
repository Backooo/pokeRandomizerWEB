"""Vanilla FireRed with Route 1's grass all Unown: does the wild battle start?"""
import struct
from g3 import G3

WILD = int(__import__("sys").argv[1], 16)
rom = bytearray(open("fr-vanilla.gba", "rb").read())
at = WILD
while rom[at] != 0xFF:
    group, num, land = rom[at], rom[at + 1], struct.unpack_from("<I", rom, at + 4)[0]
    if (group, num) == (3, 19) and land:
        slots = struct.unpack_from("<I", rom, land - 0x08000000 + 4)[0] - 0x08000000
        for i in range(12):
            struct.pack_into("<H", rom, slots + 4 * i + 2, 201)
        break
    at += 20
open("fr-unown.gba", "wb").write(rom)
g = G3("frlg", "fr-unown.gba", "fr_r1c.state")
g.wait(5); print(g.walk("UUL")); g.clear_battle()
for i in range(800):
    g.step("left" if (i // 2) % 2 == 0 else "right", tries=1)
    if g.enemy_species()[0] or g.read(0x02022B4C, 4) != b"\0\0\0\0":
        break
print("step", i, "enemy", g.enemy_species(), g.pos())
g.wait(900)
print("after 900 frames: enemy", g.enemy_species(), "battle text:", g.battle_text()[:60])
g.shot("fr_unown.png")

"""Route 29 grass full of Unown in seed-1 Crystal: no patch, only the encounter check, both checks."""
import sys
import random
from gb import Game
import walk as W

W.Y, W.X, W.MAP = 0xDCB7, 0xDCB8, 0xDCB6
W.HOLD = 3
WILD, UNOWN = 0x2A5E9, 201
CHECK, REROLL = 0x2A1B7, 0x3E9C6  # Crystal (U) UnownAvailabilityPatchOffsets
TILEMAP = 0xC4A0

g0 = Game("crystal-seed1.gbc", "c_r29.state")
group, number = g0.m(0xDCB5), g0.m(0xDCB6)
g0.pb.stop(save=False)
rom = bytearray(open("crystal-seed1.gbc", "rb").read())
at = WILD
while rom[at] != 0xFF and (rom[at], rom[at + 1]) != (group, number):
    at += 47
assert (rom[at], rom[at + 1]) == (group, number), "Route 29 not found"
for i in range(21):
    rom[at + 5 + 2 * i + 1] = UNOWN
assert rom[CHECK] == 0x20 and rom[REROLL] == 0x38
variants = {"none": [], "check only": [(CHECK, b"\x18")], "both": [(CHECK, b"\x18"), (REROLL, b"\x00\x00")]}
for name, patches in variants.items():
    data = bytearray(rom)
    for offset, bytes_ in patches:
        data[offset:offset + len(bytes_)] = bytes_
    path = f"unown-{name.replace(' ', '_')}.gbc"
    open(path, "wb").write(data)
    g = Game(path, "c_r29.state")
    rng = random.Random(3)
    result = "no encounter in 600 steps"
    for i in range(600):
        if g.m(0xD22D) == 1:
            menu = False
            for _ in range(60):
                g.wait(30)
                screen = bytes(g.m(TILEMAP + k) for k in range(360))
                if b"\x85\x88\x86\x87\x93" in screen:  # FIGHT
                    menu = True
                    break
            result = f"battle with species {g.m(0xD206)}, " + ("menu shown" if menu else "no battle menu after 1800 frames")
            g.shot(f"unown_{name.replace(' ', '_')}.png")
            break
        if any(g.m(TILEMAP + k) == 0x79 for k in range(360)):
            g.press("b", gap=20); continue
        m = g.m(0xDCB6)
        if m != number:
            W.step(g, "left" if m == 4 else "right"); continue
        W.step(g, rng.choice(["left", "right", "up", "down"]))
    print(f"{name}: {result}")
    g.pb.stop(save=False)

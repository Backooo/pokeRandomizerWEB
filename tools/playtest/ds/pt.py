"""Platinum helpers: player coordinates from the map object (found by find_obj.py), walking."""
import array
from nds import DS

BASE, SIZE = 0x02000000, 0x400000


def s32(d, a):
    v = d.u32(a)
    return v - (1 << 32) if v >= 1 << 31 else v


class Walker:
    def __init__(self, d, addr=None):
        self.d, self.addr = d, addr

    def pos(self):
        return s32(self.d, self.addr), s32(self.d, self.addr + 8)

    def find(self):
        """Re-finds the coordinates after a map change: step and diff."""
        d = self.d
        snap = lambda: (lambda a: (a.frombytes(bytes(d.emu.memory.unsigned[BASE:BASE + SIZE])), a)[1])(array.array("i"))
        for first, second, axis, sign in [("right", "left", 0, 1), ("left", "right", 0, -1), ("down", "up", 2, 1), ("up", "down", 2, -1)]:
            s0 = snap(); d.press(first, hold=20, gap=40); s1 = snap()
            c = [i for i in range(3, len(s1) - 3) if s1[i + axis] == s0[i + axis] + sign and s1[i - 3 + axis] == s0[i + axis] and abs(s0[i]) < 4096 and abs(s0[i + 2]) < 4096]
            if not c:
                continue
            d.press(second, hold=20, gap=40); s2 = snap()
            c = [i for i in c if s2[i + axis] == s0[i + axis]]
            if c:
                self.addr = BASE + 4 * c[0]
                return self.addr
        raise RuntimeError("player coordinates not found")

    def step(self, direction):
        before = self.pos()
        for _ in range(2):
            self.d.press(direction, hold=18, gap=30)
            if self.pos() != before:
                return True
        return False

    def go(self, x, z, limit=200):
        """Greedy walk; tries the other axis when blocked. Returns the final position."""
        for _ in range(limit):
            px, pz = self.pos()
            if (px, pz) == (x, z):
                break
            moves = []
            if px != x:
                moves.append("right" if x > px else "left")
            if pz != z:
                moves.append("down" if z > pz else "up")
            if not any(self.step(m) for m in moves):
                break
        return self.pos()

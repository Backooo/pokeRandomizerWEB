import sys
from gba import GBA

SB1_PTR, STRVAR4 = 0x03005008, 0x02021D18
PARTY_COUNT, PARTY, ENEMY_COUNT, ENEMY = 0x02024029, 0x02024284, 0x0202402A, 0x0202402C
CHARS = {0x00: " ", 0xAB: "!", 0xAC: "?", 0xAD: ".", 0xAE: "-", 0xB0: "…", 0xB4: "'", 0xB8: ",", 0x1B: "é",
         0xBA: "/", 0xFE: " / ", 0xFA: " / ", 0xFB: " // "}
CHARS.update({0xBB + i: chr(65 + i) for i in range(26)})
CHARS.update({0xD5 + i: chr(97 + i) for i in range(26)})
CHARS.update({0xA1 + i: chr(48 + i) for i in range(10)})


def decode(b):
    out = []
    for c in b:
        if c == 0xFF:
            break
        out.append(CHARS.get(c, "·"))
    return "".join(out)


class FR(GBA):
    def text(self):
        return decode(self.read(STRVAR4, 300))

    def pos(self):
        sb1 = self.u32(SB1_PTR)
        x, y = self.u16(sb1), self.u16(sb1 + 2)
        return self.u8(sb1 + 4), self.u8(sb1 + 5), x, y

    def step(self, direction, tries=4):
        before = self.pos()
        for _ in range(tries):
            self.cur = __import__("libretro.api.input", fromlist=["JoypadState"]).JoypadState(**{direction: True})
            for _ in range(40):
                self.wait(1)
                if self.pos() != before:
                    break
            self.cur = __import__("libretro.api.input", fromlist=["JoypadState"]).JoypadState()
            self.wait(12)
            if self.pos() != before:
                return True
        return False

    def walk(self, path):
        names = {"U": "up", "D": "down", "L": "left", "R": "right"}
        for i, d in enumerate(path):
            if not self.step(names[d]):
                return f"blocked at {i} ({d}) at {self.pos()}"
        return self.pos()

    def party(self):
        n = self.u8(PARTY_COUNT)
        return [(self.mon_species(PARTY + 100 * i), self.u8(PARTY + 100 * i + 84)) for i in range(n)]

    def enemy(self):
        n = self.u8(ENEMY_COUNT)
        return [(self.mon_species(ENEMY + 100 * i), self.u8(ENEMY + 100 * i + 84)) for i in range(n)]

    def talk(self, stop=None, limit=200, gap=30, log=True):
        """Presses A, printing each new message, until stop appears in one."""
        last = None
        for _ in range(limit):
            t = self.text()
            if t != last:
                if log:
                    print("|", t)
                last = t
                if stop and stop in t:
                    return t
            self.press("a", gap=gap)
        return None


if __name__ == "__main__":
    rom = "fr-seed1.gba"
    src, dst, keys = sys.argv[1], sys.argv[2], sys.argv[3]
    g = FR(rom, src if src != "-" else None)
    shots = []
    for k, group in enumerate(keys.split(",")):
        group = group.strip()
        if group.startswith("w"):
            g.wait(int(group[1:]))
        elif group.startswith("talk:"):
            g.talk(group[5:])
        elif group.startswith("walk:"):
            print("walk", g.walk(group[5:]))
        else:
            name, _, times = group.partition("*")
            g.press(name, times=int(times or 1), gap=30)
        g.shot(f"k{k}.png"); shots.append(f"k{k}.png")
    print("pos", g.pos(), "party", g.party(), "text", g.text()[:120])
    g.save(dst)
    from PIL import Image
    ims = [Image.open(p) for p in shots[-8:]]
    strip = Image.new("RGB", (len(ims) * 245, 160), "white")
    for i, im in enumerate(ims):
        strip.paste(im, (i * 245, 0))
    strip.resize((strip.width // 2 * 1, 80) if False else strip.size).save("strip.png")

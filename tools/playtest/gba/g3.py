"""Gen 3 helpers on top of fr.py for every GBA game: RAM addresses per pret symbol file."""
import sys
import fr
from fr import FR, decode
from libretro.api.input import JoypadState

GAMES = {
    "frlg": dict(sb1_ptr=0x03005008, strvar4=0x02021D18, party_count=0x02024029, party=0x02024284,
                 enemy_count=0x0202402A, enemy=0x0202402C, flags=0x02022B4C, battle_text=0x0202298C,
                 pc_items=0x298),
    "em": dict(sb1_ptr=0x03005D8C, strvar4=0x02021FC4, party_count=0x020244E9, party=0x020244EC,
               enemy_count=0x020244EA, enemy=0x02024744, flags=0x02022FEC, battle_text=0x02022E2C,
               pc_items=0x498),
    "rs": dict(sb1=0x02025734, strvar4=0x020234CC, party_count=0x03004350, party=0x03004360,
               enemy_count=0x030045B8, enemy=0x030045C0, flags=0x020239F8, battle_text=0x020238CC,
               pc_items=0x498),
}


class G3(FR):
    def __init__(self, game, rom, state=None):
        self.a = GAMES[game]
        super().__init__(rom, state)

    def sb1(self):
        return self.a["sb1"] if "sb1" in self.a else self.u32(self.a["sb1_ptr"])

    def text(self):
        return decode(self.read(self.a["strvar4"], 300))

    def battle_text(self):
        return decode(self.read(self.a["battle_text"], 120))

    def pos(self):
        sb1 = self.sb1()
        return self.u8(sb1 + 4), self.u8(sb1 + 5), self.u16(sb1), self.u16(sb1 + 2)

    def party(self):
        n = self.u8(self.a["party_count"])
        return [(self.mon_species(self.a["party"] + 100 * i), self.u8(self.a["party"] + 100 * i + 84)) for i in range(min(n, 6))]

    def enemy_species(self):
        return self.mon_species(self.a["enemy"]), self.u8(self.a["enemy"] + 84)

    def in_battle(self):
        return self.read(self.a["flags"], 4) != b"\0\0\0\0"

    def clear_battle(self):
        self.write(self.a["flags"], b"\0\0\0\0"); self.write(self.a["enemy"], b"\0" * 8)

    def pc(self, n=2):
        sb1 = self.sb1() + self.a["pc_items"]
        return [(self.u16(sb1 + 4 * i), self.u16(sb1 + 4 * i + 2)) for i in range(n)]

    def until_free(self, limit=200, button="a", log=False):
        """Presses button until the player can walk (position changes on a test step is not used:
        waits for no new text for a while)."""
        last, same = None, 0
        for _ in range(limit):
            t = self.text()
            if t != last:
                if log:
                    print("|", t[:150])
                last, same = t, 0
            else:
                same += 1
            self.press(button, gap=30)


def strip(paths, out="strip.png"):
    from PIL import Image
    ims = [Image.open(p) for p in paths]
    w = Image.new("RGB", (245 * len(ims), 160), "white")
    for i, im in enumerate(ims):
        w.paste(im, (i * 245, 0))
    w.save(out)


if __name__ == "__main__":
    game, rom, src, dst, keys = sys.argv[1:6]
    g = G3(game, rom, src if src != "-" else None)
    g.wait(2)
    shots = []
    for k, group in enumerate(keys.split(",")):
        group = group.strip()
        if group.startswith("w") and group[1:].isdigit():
            g.wait(int(group[1:]))
        elif group.startswith("walk:"):
            print("walk", g.walk(group[5:]))
        elif group.startswith("hold:"):
            d, _, n = group[5:].partition("/")
            g.hold(d, int(n or 20)); g.wait(60)
        else:
            name, _, times = group.partition("*")
            g.press(name, times=int(times or 1), gap=30)
        g.shot(f"k{k}.png"); shots.append(f"k{k}.png")
    print("pos", g.pos(), "party", g.party(), "text", g.text()[-100:])
    g.save(dst)
    strip(shots[-8:])

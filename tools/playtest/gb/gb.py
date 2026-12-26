"""A thin PyBoy wrapper for scripted checks: buttons, memory, screenshots, states."""
import warnings

warnings.filterwarnings("ignore")
from pyboy import PyBoy  # noqa: E402


class Game:
    def __init__(self, rom, state=None, ram=None):
        extra = {"ram_file": open(ram, "rb")} if ram else {}
        self.pb = PyBoy(rom, window="null", sound_emulated=False, **extra)
        self.pb.set_emulation_speed(0)
        if state:
            with open(state, "rb") as f:
                self.pb.load_state(f)

    def wait(self, frames):
        self.pb.tick(frames, False)

    def press(self, button, times=1, gap=24):
        for _ in range(times):
            self.pb.button(button, 4)
            self.pb.tick(gap, False)

    def m(self, address):
        return self.pb.memory[address]

    def shot(self, path):
        self.pb.tick(1, True)
        self.pb.screen.image.save(path)

    def save(self, path):
        with open(path, "wb") as f:
            self.pb.save_state(f)

    def stop(self):
        self.pb.stop(save=True)


# Gen 1/2 character codes (pokered charmap.asm), enough to read menus and dialogue
CHARS = {0x7F: " ", 0xE0: "'", 0xE3: "-", 0xE6: "?", 0xE7: "!", 0xE8: ".", 0xF4: ",", 0xBA: "é", 0xED: ">", 0xEE: "v", 0xF3: "/", 0x9A: "(", 0x9B: ")", 0x9C: ":"}
for i in range(26):
    CHARS[0x80 + i] = chr(65 + i)
    CHARS[0xA0 + i] = chr(97 + i)
for i in range(10):
    CHARS[0xF6 + i] = str(i)


def screen_text(game, tilemap, width=20, height=18):
    rows = []
    for y in range(height):
        row = "".join(CHARS.get(game.m(tilemap + y * width + x), "·") for x in range(width))
        rows.append(row)
    return "\n".join(rows)


def press_until(game, text_of, wanted, button="a", limit=400, gap=12):
    """Presses `button` until `wanted` is on screen; returns the screen text."""
    for _ in range(limit):
        screen = text_of()
        if wanted in screen:
            return screen
        game.press(button, gap=gap)
    raise RuntimeError(f"never saw {wanted!r}; screen:\n{text_of()}")

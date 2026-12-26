"""A thin py-desmume wrapper: frames, buttons, touch, memory, screenshots, states."""
from desmume.emulator import DeSmuME
from desmume.controls import Keys, keymask


class DS:
    def __init__(self, rom, state=None):
        self.emu = DeSmuME()
        self.emu.open(rom)
        self.emu.volume_set(0)
        if state:
            self.emu.savestate.load_file(state)

    def wait(self, frames):
        for _ in range(frames):
            self.emu.cycle(with_joystick=False)

    def press(self, key, times=1, hold=6, gap=30):
        k = keymask(getattr(Keys, "KEY_" + key.upper()))
        for _ in range(times):
            self.emu.input.keypad_add_key(k)
            self.wait(hold)
            self.emu.input.keypad_rm_key(k)
            self.wait(gap)

    def touch(self, x, y, hold=12, gap=30):
        for _ in range(hold):
            self.emu.input.touch_set_pos(x, y)
            self.emu.cycle(with_joystick=False)
        self.emu.input.touch_release()
        self.wait(gap)

    def shot(self, path):
        self.emu.screenshot().save(path)

    def save(self, path):
        self.emu.savestate.save_file(path)

    def u8(self, a):
        return self.emu.memory.unsigned[a]

    def u16(self, a):
        return self.u8(a) | self.u8(a + 1) << 8

    def u32(self, a):
        return self.u16(a) | self.u16(a + 2) << 16

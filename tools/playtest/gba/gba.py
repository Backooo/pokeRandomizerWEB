"""A thin libretro.py + mGBA core wrapper for scripted GBA checks: buttons, EWRAM, screenshots, states."""
import os
from libretro import Session, ArrayVideoDriver
from libretro.api.input import JoypadState

# the mGBA libretro core (mgba_libretro.dll / .so / .dylib), see ../README.md
CORE = os.environ.get("MGBA_CORE", os.path.join(os.path.dirname(__file__), "mgba_libretro.dll"))
EWRAM = 0x02000000
ORDER = ["GAEM", "GAME", "GEAM", "GEMA", "GMAE", "GMEA", "AGEM", "AGME", "AEGM", "AEMG", "AMGE", "AMEG",
         "EGAM", "EGMA", "EAGM", "EAMG", "EMGA", "EMAG", "MGAE", "MGEA", "MAGE", "MAEG", "MEGA", "MEAG"]


class GBA:
    def __init__(self, rom, state=None):
        self.cur = JoypadState()

        def poll():
            while True:
                yield self.cur

        self.s = Session(CORE, rom, input=poll, video=ArrayVideoDriver)
        self.s.__enter__()
        if state:
            with open(state, "rb") as f:
                self.s.core.unserialize(f.read())

    def wait(self, frames):
        for _ in range(frames):
            self.s.run()

    def hold(self, button, frames):
        self.cur = JoypadState(**{button: True})
        self.wait(frames)
        self.cur = JoypadState()

    def press(self, button, times=1, hold=4, gap=24):
        for _ in range(times):
            self.hold(button, hold)
            self.wait(gap)

    def region(self, address):
        """(buffer, start) of the memory map region holding address (EWRAM, IWRAM, ...)."""
        import ctypes
        m = self.s.memory_maps
        for i in range(len(m)):
            d = m[i]
            if d.start <= address < d.start + d.len:
                ptr = d.ptr if isinstance(d.ptr, int) else ctypes.cast(d.ptr, ctypes.c_void_p).value
                return (ctypes.c_ubyte * d.len).from_address(ptr), d.start
        raise ValueError(hex(address))

    def read(self, address, n):
        buf, start = self.region(address)
        return bytes(buf[address - start:address - start + n])

    def write(self, address, data):
        buf, start = self.region(address)
        for i, b in enumerate(data):
            buf[address - start + i] = b

    def u8(self, address):
        return self.read(address, 1)[0]

    def u16(self, address):
        return int.from_bytes(self.read(address, 2), "little")

    def u32(self, address):
        return int.from_bytes(self.read(address, 4), "little")

    def mon_species(self, address):
        """Species of the Pokémon struct at address (party or enemy party), decrypted."""
        personality, ot = self.u32(address), self.u32(address + 4)
        if personality == 0 and ot == 0:
            return 0
        growth = ORDER[personality % 24].index("G") * 12
        word = self.u32(address + 32 + growth) ^ personality ^ ot
        return word & 0xFFFF

    def shot(self, path):
        from PIL import Image
        shot = self.s.video.screenshot()
        Image.frombytes("RGBA", (shot.width, shot.height), bytes(shot.data)).convert("RGB").save(path)

    def save(self, path):
        buf = bytearray(self.s.core.serialize_size())
        self.s.core.serialize(buf)
        with open(path, "wb") as f:
            f.write(buf)

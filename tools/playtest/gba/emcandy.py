import ctypes, sys
from gba import GBA
rom, sav = sys.argv[1:3]
g = GBA(rom)
core = g.s.core
size = core.get_memory_size(0)
ptr = core.get_memory_data(0)
data = open(sav, "rb").read()[:size]
addr = ptr if isinstance(ptr, int) else ctypes.cast(ptr, ctypes.c_void_p).value
ctypes.memmove(addr, data, len(data))
print("save ram", hex(size))
g.wait(600)
for _ in range(5):
    g.press("start", gap=90)
for _ in range(5):
    g.press("a", gap=120)
g.wait(300)
sb1 = g.u32(0x03005D8C)
items = [(g.u16(sb1 + 0x498 + 4 * i), g.u16(sb1 + 0x498 + 4 * i + 2)) for i in range(3)]
print("sb1", hex(sb1), "pc items", items)
g.shot("emcandy.png")

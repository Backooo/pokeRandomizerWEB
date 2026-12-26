import sys
from nds import DS
rom, state, out = sys.argv[1:4]
d = DS(rom, state)
d.wait(30)
d.shot(out)

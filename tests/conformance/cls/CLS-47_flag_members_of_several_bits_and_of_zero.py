# typy-test: CLS-47
# typy-expect: accepted
from enum import Flag, IntFlag


class Mode(Flag):
    READ = 1
    WRITE = 2
    BOTH = 3
    NONE = 0


class Wide(Flag):
    PAIR = 3


class Bits(IntFlag):
    ZERO = 0
    ONE = 1


class Four(Flag):
    A = 1
    B = 2
    C = 4
    AB = 3


print(list(Mode), len(Mode), repr(Mode.BOTH), Mode.READ | Mode.WRITE is Mode.BOTH)
print(Mode(0) is Mode.NONE, repr(~(Mode.READ | Mode.WRITE)), repr(Mode.BOTH & Mode.READ))
print(list(Mode.BOTH), len(Mode.BOTH), Mode.BOTH.name, str(Mode.NONE), bool(Mode.NONE))
print(list(Wide), repr(Wide.PAIR), repr(Wide(1)))
print(list(Bits), repr(Bits.ZERO), Bits.ZERO + 1, repr(Bits(0)))
print(repr(Four.A | Four.B | Four.C), repr(~Four.C), list(Four.AB), repr(Four(3)), Four["AB"])

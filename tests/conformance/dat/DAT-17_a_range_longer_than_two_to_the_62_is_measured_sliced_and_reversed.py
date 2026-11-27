# typy-test: DAT-17, LIB-40
# typy-expect: accepted
import sys


def main() -> None:
    edge = range(2**62)
    widest = range(-(2**62), 2**62 - 1)
    print(len(edge), len(widest), len(widest) == sys.maxsize)
    print(edge[-1], edge[2**61], widest[-1], widest[0])
    huge = range(2**64)
    print(huge[1:3], huge[::2**62], huge[-2:], huge[:-(2**70)], huge[2**70::-1])
    print(huge[2**63], huge[-(2**63)], huge.index(2**63 + 5), huge.count(2**64))
    back = range(2**64, 0, -3)
    print(back[1:4], back[-1:-(2**70):-1], back[2**62:2**62 + 2])
    total = 0
    for value in reversed(range(2**63 - 3, 2**63 + 2)):
        total += value
        print(value)
    print(total)
    for value in reversed(range(2**62 - 2, 2**62 + 1, 2)):
        print(value)
    print([value for value in reversed(range(-(2**62), -(2**62) + 7, 3))])
    print(list(reversed(range(0, 10, 3))), list(reversed(range(5, 0, -2))), list(reversed(range(3, 3))))


main()

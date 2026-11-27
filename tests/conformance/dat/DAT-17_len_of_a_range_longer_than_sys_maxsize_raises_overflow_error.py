# typy-test: DAT-17
# typy-expect: accepted
import sys


def main() -> None:
    for span in [range(sys.maxsize), range(-1, sys.maxsize), range(2**64), range(0, -(2**70), -1)]:
        try:
            print(len(span))
        except OverflowError as error:
            print("OverflowError", error)
    print(bool(range(2**64)), range(2**64)[-1], 2**63 in range(2**64))


main()

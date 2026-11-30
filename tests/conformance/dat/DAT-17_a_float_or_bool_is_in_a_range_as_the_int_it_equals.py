# typy-test: DAT-17, EXP-07
# typy-expect: accepted
def main() -> None:
    evens = range(0, 10, 2)
    print(4.0 in evens, 3.0 in evens, 4.5 in evens, -0.0 in evens, 10.0 in evens)
    print(float("nan") in evens, float("inf") in evens, float("-inf") in range(-5, 5))
    print(True in range(2), False in range(1, 3), True not in range(0, 4, 2))
    print(2.0**70 in range(0, 2**71, 2**69), 1e300 in range(10), -3.0 in range(-3, 0))
    flags = [value in range(3) for value in [0.0, 0.5, 2.0, 3.0]]
    print(flags)
    ratio = 7 / 2
    if ratio * 2 in range(10):
        print("whole")


main()

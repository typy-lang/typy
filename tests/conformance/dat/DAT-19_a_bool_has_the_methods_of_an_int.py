# typy-test: DAT-19
# typy-expect: accepted
# A bool is an int in CPython, so it has every method of one, called on 0 or 1.
def flags() -> list[bool]:
    return [True, False]


for flag in flags():
    print(flag.bit_length(), flag.bit_count(), flag.to_bytes(2, "little"))
    print(flag.as_integer_ratio(), flag.to_bytes(1, "big", signed=True))
print(True.bit_length() + False.bit_count())

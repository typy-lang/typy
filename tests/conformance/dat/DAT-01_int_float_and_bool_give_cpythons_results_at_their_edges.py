# typy-test: DAT-01, DAT-02, DAT-03, DAT-19, EXP-02
# typy-expect: accepted
# `int`, `float` and `bool` give CPython's results at the edges of the inline range, of the
# double and of their conversions, with the messages of the errors they raise.


def check_int_inline_edges() -> None:
    small = -(2**62)
    large = 2**62 - 1
    print(small, large, small - 1, large + 1, -small, large * 2, small // -1, abs(small), large + 1 - 1 == large)


def check_int_wide() -> None:
    values = [2**63, 2**64 - 1, -(2**100), 10**30 + 7, 3**200 % 1000007]
    print(values, [v.bit_length() for v in values], sum(values) % 97, max(values) // min(values))


def check_int_bits() -> None:
    print(5 & 3, 5 | 3, 5 ^ 3, ~5, 1 << 70, (1 << 70) >> 68, -1 >> 5, -(2**65) >> 1, 7 << 0)
    try:
        print(1 << -1)
    except ValueError as error:
        print("ValueError", error)


def check_int_parse_and_text() -> None:
    print(int("42"), int(" -7 "), int("1_000"), int("ff", 16), int("0b101", 0), int("z", 36), int(3.99), int(-3.99), int(True))
    print(str(10**25), hex(255), oct(8), bin(-5), format(255, "x"), format(1234567, "_"), repr(-0))
    try:
        int("4.5")
    except ValueError as error:
        print("ValueError", error)
    try:
        int("12", 1)
    except ValueError as error:
        print("ValueError", error)


def check_int_methods() -> None:
    print((255).bit_length(), (255).bit_count(), (1024).to_bytes(2, "big"), int.from_bytes(b"\x01\x00", "little"), (7).as_integer_ratio())
    print(pow(3, 4), pow(3, 4, 5), pow(2, -1, 7), round(1234, -2), round(1250, -2), round(1350, -2))


def check_float_text() -> None:
    for value in [0.1, 1e16, 1e-7, 123456789.0, 1.5e300, 5e-324, -0.0, 2.5, 1 / 3, 1e22, 1e23]:
        print(repr(value), str(value), value.is_integer())


def check_float_special() -> None:
    inf = float("inf")
    nan = float("nan")
    print(inf, -inf, nan, inf > 1e308, nan == nan, nan != nan, inf - inf, 0.0 * inf, float("-0.0"), float(" 1e3 "))
    try:
        float("abc")
    except ValueError as error:
        print("ValueError", error)


def check_float_round_format() -> None:
    for value in [2.5, 3.5, -2.5, 0.125, 2.675, 1e20]:
        print(round(value), round(value, 1), round(value, 2), f"{value:.3g}|{value:e}|{value:10.2f}|{value:g}")


def check_float_power() -> None:
    print(2.0**10, 2.0**-1, 0.0**0, (-8.0) ** 2.0, 10.0**308, 2.0**0.5)
    try:
        print(10.0**309)
    except OverflowError as error:
        print("OverflowError", error)


def check_int_float_mixed() -> None:
    print(1 + 2.5, 7 / 2, 2**53 + 1 == float(2**53 + 1), 10**20 > 1e19, 3 == 3.0, hash(3) == hash(3.0), float(10**18))
    try:
        print(float(10**400))
    except OverflowError as error:
        print("OverflowError", error)


def check_bool_values() -> None:
    print(True + True, True * 3, -True, abs(False), True / 2, True // 2, sum([True, True, False]), True & False, True | False, True ^ True)
    print(int(True), float(False), str(True), repr(False), bool(0), bool(0.0), bool(-1), bool(""), bool("0"), True == 1, hash(True) == hash(1))


def check_bool_methods() -> None:
    print(True.bit_length(), False.bit_count(), max(True, False), round(True))


check_int_inline_edges()
check_int_wide()
check_int_bits()
check_int_parse_and_text()
check_int_methods()
check_float_text()
check_float_special()
check_float_round_format()
check_float_power()
check_int_float_mixed()
check_bool_values()
check_bool_methods()

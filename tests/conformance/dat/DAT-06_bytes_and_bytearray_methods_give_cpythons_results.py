# typy-test: DAT-06, LIB-28, LIB-39
# typy-expect: accepted
# Each method and operator of `bytes` and `bytearray` gives CPython's result: items as `int`,
# slices, searches, splitting, ASCII-only case and whitespace, `hex`, changes in place, and
# the messages of the errors they raise.


def check_items_and_slices() -> None:
    data = b"hello"
    print(data[0], data[-1], data[1:3], data[::-1], data[100:], len(data), list(data))
    try:
        print(data[10])
    except IndexError as error:
        print("IndexError", error)


def check_searches() -> None:
    data = b"banana"
    print(data.find(b"an"), data.rfind(b"an"), data.count(b"a"), data.index(b"n"), data.find(110), data.count(97))
    print(data.startswith(b"ba"), data.endswith((b"x", b"na")), b"an" in data, 98 in data)
    try:
        data.index(b"z")
    except ValueError as error:
        print("ValueError", error)


def check_split_join_strip() -> None:
    print(b"a,b,,c".split(b","), b" a b\t c ".split(), b"x".join([b"1", b"2"]), b"  hi \n".strip(), b"xxhixx".strip(b"x"))
    print(b"one\ntwo\r\n".splitlines(), b"k=v".partition(b"="), b"a\xa0b".split())


def check_case_ascii_only() -> None:
    print(b"Hello \xe9".upper(), b"HeLLo".lower(), b"hello world".title(), b"abc".isalpha(), b"\xe9".isalpha(), b"123".isdigit())


def check_replace_pad() -> None:
    print(b"aaa".replace(b"a", b"b", 2), b"ab".center(6, b"*"), b"7".zfill(3), b"a\tb".expandtabs(4))


def check_hex_and_conversions() -> None:
    print(b"\x00\xff\x10".hex(), bytes(3), bytes([65, 66]), bytes("h\u00e9", "utf-8"), repr(b"a'\"\n\x7f"))


def check_compare_concat() -> None:
    print(b"a" < b"b", b"ab" < b"abc", b"a" + b"b", b"ab" * 2, b"" == bytes(), max(b"az"))


def check_bytearray_changes() -> None:
    buffer = bytearray(b"hello")
    buffer[0] = 72
    buffer.append(33)
    buffer.extend(b"??")
    buffer[1:3] = b"EE"
    del buffer[-1]
    print(buffer, buffer.pop(), buffer, len(buffer))
    buffer.insert(0, 62)
    buffer.remove(33)
    buffer.reverse()
    print(buffer, bytes(buffer), buffer == b"olEEH>", buffer.find(b"E"))


def check_bytearray_errors() -> None:
    buffer = bytearray(b"ab")
    try:
        buffer[0] = 256
    except ValueError as error:
        print("ValueError", error)
    try:
        buffer.remove(99)
    except ValueError as error:
        print("ValueError", error)
    try:
        bytearray().pop()
    except IndexError as error:
        print("IndexError", error)


def check_bytearray_augmented() -> None:
    buffer = bytearray(b"ab")
    alias = buffer
    buffer += b"cd"
    buffer *= 2
    print(buffer, alias, buffer.decode(), buffer.upper(), buffer.hex())


check_items_and_slices()
check_searches()
check_split_join_strip()
check_case_ascii_only()
check_replace_pad()
check_hex_and_conversions()
check_compare_concat()
check_bytearray_changes()
check_bytearray_errors()
check_bytearray_augmented()

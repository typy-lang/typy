# typy-test: DAT-05, DAT-11, DAT-12, LIB-03
# typy-expect: accepted
# Each method and operator of `str` gives CPython's result over ASCII and other Unicode text:
# searching, splitting, case, padding, testing, slicing by code point, and the messages of
# the errors it raises.


def check_index_slice_code_points() -> None:
    text = "h\u00e9llo \U0001f600 w\u00f6rld"
    print(len(text), text[1], text[6], text[-1], text[::-1], text[2:9:2], text[100:], text[-100:3])
    try:
        print(text[50])
    except IndexError as error:
        print("IndexError", error)


def check_searches() -> None:
    text = "banana band"
    print(text.find("an"), text.find("an", 2), text.find("an", 2, 4), text.rfind("an"), text.find("x"))
    print(text.index("band"), text.rindex("a"), text.count("an"), text.count(""), text.find(""), text.rfind(""))
    print(text.startswith("ban"), text.startswith(("x", "band"), 7), text.endswith("nd"), text.endswith(("a",)))
    try:
        text.index("zz")
    except ValueError as error:
        print("ValueError", error)


def check_split_join() -> None:
    print("a,b,,c".split(","), "a b  c ".split(), "a,b,c".split(",", 1), "a,b,c".rsplit(",", 1))
    print("  x  y ".split(None, 1), "".split(), "".split(","), "abc".split("abc"))
    none: list[str] = []
    print("one\ntwo\r\nthree\rfour".splitlines(), "x\n".splitlines(True), "-".join(["a", "b", "c"]), "".join(none))
    try:
        "abc".split("")
    except ValueError as error:
        print("ValueError", error)


def check_partition() -> None:
    print("key=value=x".partition("="), "key".partition("="), "a=b=c".rpartition("="), "abc".rpartition("z"))


def check_case() -> None:
    print("hello World".upper(), "HeLLo".lower(), "hello world".title(), "hello".capitalize(), "HeLLo".swapcase())
    print("stra\u00dfe".upper(), "\u0130".lower() == "i\u0307", "\u03a3\u0391\u03a3".lower(), "\ufb01".upper(), "ss".casefold() == "\u00df".casefold())


def check_strip_and_pad() -> None:
    print(repr("  x  ".strip()), repr("xxhixx".strip("x")), repr("  x".lstrip()), repr("x  ".rstrip()), repr("\u2003x\u00a0".strip()))
    print("ab".center(7, "*"), "ab".ljust(5, "."), "ab".rjust(5), "42".zfill(5), "-42".zfill(5), "+7".zfill(4))
    print("a\tbc\td".expandtabs(), "a\tb".expandtabs(4), "prefix_body".removeprefix("prefix_"), "file.txt".removesuffix(".txt"))


def check_tests() -> None:
    for sample in ["abc", "ABC", "Abc Def", "123", "\u0663", "\u00bd", "a1", " \t", "", "_x", "x y"]:
        print(repr(sample), sample.isalpha(), sample.isupper(), sample.istitle(), sample.isdigit(), sample.isnumeric(), sample.isdecimal(), sample.isalnum(), sample.isspace(), sample.isidentifier(), sample.isprintable(), sample.isascii())


def check_replace() -> None:
    print("aaaa".replace("a", "b"), "aaaa".replace("a", "b", 2), "abc".replace("", "-"), "abc".replace("x", "y"), "aaa".replace("a", "", -1))


def check_compare_and_operators() -> None:
    print("a" < "b", "Z" < "a", "abc" < "abd", "ab" < "abc", "" < "a", "\U0001f600" > "\uffff", "a" * 3, "ab" + "cd", "x" * 0, "x" * -2)
    print("b" in "abc", "" in "abc", "abc" not in "ab", max("hello"), sorted("cab"), min(["b", "a"]))


def check_conversions() -> None:
    print(str(5), str(-0.0), str(None), str(True), repr("it's"), repr('say "hi"'), repr("a\nb\x00\u200b"), ord("\u20ac"), chr(8364))
    try:
        chr(0x110000)
    except ValueError as error:
        print("ValueError", error)


def check_encode_decode() -> None:
    print("h\u00e9".encode(), "h\u00e9".encode("latin-1"), "h\u00e9".encode("ascii", "replace"), "h\u00e9".encode("ascii", "ignore"), b"h\xc3\xa9".decode())
    try:
        "h\u00e9".encode("ascii")
    except UnicodeEncodeError as error:
        print("UnicodeEncodeError", error)
    try:
        b"\xff".decode()
    except UnicodeDecodeError as error:
        print("UnicodeDecodeError", error)


def check_percent() -> None:
    print("%s is %d, %.2f, %5s|%-5s|, %x %o %e %%" % ("n", 42, 3.14159, "r", "l", 255, 8, 12345.678))


def check_fstrings() -> None:
    value = 3.14159
    width = 8
    print(f"{value:.2f}|{value:>{width}.3f}|{42:08b}|{'s':^5}|{1234567:,}|{0.5:%}|{value=}|{-7:+}")


def check_iteration() -> None:
    print([c for c in "ab\u00e9"], list(reversed("abc")), "".join(sorted("hello")), list(enumerate("xy")))


def check_count_hash() -> None:
    print("abc" == "ab" + "c", hash("abc") == hash("a" + "bc"), len({"a", "a", "b"}))


check_index_slice_code_points()
check_searches()
check_split_join()
check_partition()
check_case()
check_strip_and_pad()
check_tests()
check_replace()
check_compare_and_operators()
check_conversions()
check_encode_decode()
check_percent()
check_fstrings()
check_iteration()
check_count_hash()

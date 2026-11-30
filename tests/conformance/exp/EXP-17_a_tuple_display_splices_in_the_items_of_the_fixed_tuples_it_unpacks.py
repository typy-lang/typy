# typy-test: EXP-17
# typy-expect: accepted
calls: list[str] = []


def pair(label: str) -> tuple[int, str]:
    calls.append(label)
    return (len(calls), label)


def single() -> tuple[float]:
    calls.append("single")
    return (2.5,)


def main() -> None:
    both = ("x", *pair("a"), None, *single(), *pair("b"))
    print(both, calls)
    held: tuple[str, int, str] = ("y", *pair("c"))
    print(held, held[2], len(held))
    nested = (*("p", (1, 2)), *both[:2])
    print(nested)
    words = ("q", "r")
    print((*words, *words), (*words,) == words)
    many: tuple[str, ...] = ("s", *words)
    print(many)
    for item in (0, *(len(calls), 7)):
        print(item)


main()

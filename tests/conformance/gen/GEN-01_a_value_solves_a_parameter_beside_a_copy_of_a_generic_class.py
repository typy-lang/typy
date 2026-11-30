# typy-test: GEN-01
# typy-expect: accepted
# A parameter of type `S | Box[S]` takes a value of either, and its type parameter is solved
# from whichever is given.
class Box[S: (str, bytes)]:
    def __init__(self, value: S) -> None:
        self.value = value


def unbox[S: (str, bytes)](given: S | Box[S]) -> S:
    if isinstance(given, Box):
        return given.value
    return given


print(unbox("text"), unbox(b"data"), unbox(Box("boxed")), unbox(Box(b"raw")))
print(unbox("abc").upper(), unbox(Box(b"xyz")).upper())

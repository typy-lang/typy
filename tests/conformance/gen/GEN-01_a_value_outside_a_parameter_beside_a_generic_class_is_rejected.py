# typy-test: GEN-01
# typy-expect: rejected E0404 at 15:7
class Box[S: (str, bytes)]:
    def __init__(self, value: S) -> None:
        self.value = value


def unbox[S: (str, bytes)](given: S | Box[S]) -> S:
    if isinstance(given, Box):
        return given.value
    return given


print(unbox("text"))
print(unbox(3))

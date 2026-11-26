# typy-test: GEN-12
# typy-expect: accepted
# A generic class may derive from an exception class: each copy is an exception class, raised
# and caught as CPython raises the class, and `except Failure as error` or `isinstance` gives
# some copy of it, whose members typed by its type parameter are `Any` values.
class Failure[T](Exception):
    def __init__(self, detail: T, code: int) -> None:
        super().__init__("failed " + str(code))
        self.detail = detail
        self.code = code

    def describe(self) -> str:
        return "failure " + str(self.detail) + " " + str(self.code)

    def first(self) -> T:
        return self.detail


class IntFailure(Failure[int]):
    def describe(self) -> str:
        return "int failure " + str(self.detail * 2)


def fail[T](value: T) -> None:
    raise Failure(value, 9)


def run(step: int) -> None:
    if step == 0:
        fail([1, 2])
    elif step == 1:
        raise IntFailure(21, 2)
    else:
        fail("text")


for step in range(3):
    try:
        run(step)
    except Failure as error:
        print(error.describe(), error.first(), error.code, error.args)
    try:
        run(step)
    except Exception as error:
        if isinstance(error, Failure):
            print("narrowed", error.detail, error.describe())
        else:
            print("other")

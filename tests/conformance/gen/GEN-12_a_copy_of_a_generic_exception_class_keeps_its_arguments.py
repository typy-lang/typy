# typy-test: GEN-12
# typy-expect: accepted
# A copy of a generic exception class is raised by its arguments or named with its type
# arguments, and keeps `args` and its message.
class Failure[T](Exception):
    def __init__(self, detail: T, code: int) -> None:
        super().__init__("failed")
        self.detail = detail
        self.code = code


def risky(flag: int) -> int:
    if flag == 1:
        raise Failure("bad text", 3)
    if flag == 2:
        raise Failure(2.5, 4)
    return flag


for flag in [0, 1, 2]:
    try:
        print(risky(flag))
    except Failure as error:
        print("caught", error.detail, error.code + 1, error.args, str(error))
try:
    raise Failure[int](7, 1)
except Exception as error:
    print(type(error).__name__, isinstance(error, Failure))

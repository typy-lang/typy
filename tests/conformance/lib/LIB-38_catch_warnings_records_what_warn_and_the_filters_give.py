# typy-test: LIB-38
# typy-expect: accepted
import warnings


class Custom(UserWarning):
    pass


def old_api() -> int:
    warnings.warn("old_api is deprecated", DeprecationWarning, stacklevel=2)
    return 1


def show(seen: list[warnings.WarningMessage]) -> None:
    for message in seen:
        name = message.filename.split("/")[-1]
        print(message.category.__name__, str(message.message), name, message.lineno, message.line)
    print(len(seen), "recorded")


with warnings.catch_warnings(record=True) as seen:
    warnings.simplefilter("always")
    warnings.warn("plain")
    warnings.warn("with category", RuntimeWarning)
    warnings.warn(Custom("an instance"))
    for _ in range(2):
        old_api()
    show(seen)

with warnings.catch_warnings(record=True) as seen:
    warnings.simplefilter("once")
    for _ in range(3):
        warnings.warn("once only", FutureWarning)
    warnings.filterwarnings("ignore", message="ign")
    warnings.warn("ignored text")
    warnings.warn("IGNORED in any case")
    warnings.warn("kept text")
    show(seen)

with warnings.catch_warnings():
    warnings.simplefilter("error")
    try:
        warnings.warn("now an error", UserWarning)
    except UserWarning as error:
        print("raised", type(error).__name__, error)
    try:
        old_api()
    except DeprecationWarning as error:
        print("raised", type(error).__name__, error, error.args)

with warnings.catch_warnings(record=True) as seen:
    warnings.resetwarnings()
    warnings.simplefilter("default")
    for _ in range(2):
        warnings.warn("default shows each place once")
    warnings.warn("default shows each place once")
    show(seen)
print(warnings.formatwarning("text", UserWarning, "file.py", 3, "  code  "), end="")
print(len(warnings.filters) > 0)

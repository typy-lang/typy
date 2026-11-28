# typy-test: LIB-38, LIB-42
# typy-expect: accepted
# typy-python: 3.15
import os.path


def common(paths: list[str]) -> str:
    return os.path.commonprefix(paths)


print(common(["/usr/lib", "/usr/local"]), os.path.commonprefix(["x", "y"]))
print(common(["abc", "abd"]))

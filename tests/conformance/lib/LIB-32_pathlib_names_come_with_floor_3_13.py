# typy-test: LIB-32
# typy-expect: accepted
# typy-python: 3.13
# `PurePath.full_match`, `UnsupportedOperation`, `follow_symlinks` of `is_dir` and `is_file`,
# `newline` of `read_text` and `recurse_symlinks` of `glob` and `rglob` are Python 3.13's.
import pathlib
import random
from pathlib import PurePath

print(PurePath("a/b/c.py").full_match("a/**/*.py"), PurePath("a/b/c.py").full_match("*.py"))
print(PurePath("a/B.py").full_match("a/b.py"))
print(PurePath("a/B.py").full_match("a/b.py", case_sensitive=False))
print(PurePath("").full_match("*"), PurePath("/x/y").full_match("/x/*"))
print(PurePath("x").full_match(PurePath("x")))
print(issubclass(pathlib.UnsupportedOperation, NotImplementedError))
root = pathlib.Path("/tmp") / f"typy-pathlib-313-{random.randrange(10**12)}"
(root / "sub").mkdir(parents=True)
text = root / "sub" / "f.txt"
text.write_bytes(b"one\r\ntwo\rthree\n")
print((root / "sub").is_dir(), (root / "sub").is_dir(follow_symlinks=False), text.is_dir(follow_symlinks=False))
print(text.is_file(), text.is_file(follow_symlinks=False), (root / "none").is_file(follow_symlinks=False))
print(repr(text.read_text()), repr(text.read_text(newline="")), repr(text.read_text("utf-8", None, "\n")))
print([str(path.relative_to(root)) for path in root.glob("**/*.txt", recurse_symlinks=True)])
print([str(path.relative_to(root)) for path in root.rglob("*.txt", recurse_symlinks=False)])
try:
    text.read_text(newline="x")
except ValueError as error:
    print("ValueError", error)
text.unlink()
(root / "sub").rmdir()
root.rmdir()

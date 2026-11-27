# typy-test: LIB-35
# typy-expect: accepted
import random
from pathlib import Path

# A directory of this run's own, so runs side by side never meet.
base = Path("/tmp") / f"typy-pathlib-{random.randrange(10**12)}"
base.mkdir()
(base / "a.txt").write_text("hello\r\nworld\n")
print(repr((base / "a.txt").read_text()), (base / "a.txt").read_bytes(), (base / "a.txt").is_file())
(base / "b.txt").write_text("caf\xe9\n", encoding="latin-1", newline="\r\n")
print((base / "b.txt").read_bytes(), (base / "b.txt").read_text(encoding="latin_1"))
print((base / "b.txt").read_text(errors="replace"), base.is_dir(), base.exists())
(base / "deep" / "er").mkdir(parents=True, exist_ok=True)
(base / "deep" / "er").mkdir(exist_ok=True)
(base / "deep" / "er" / "c").touch()
print(sorted(x.name for x in base.iterdir()))
print([(str(t.relative_to(base)), sorted(d), sorted(f)) for t, d, f in base.walk()])
print([str(t.relative_to(base)) for t, _, _ in base.walk(top_down=False)])
moved = (base / "a.txt").rename(base / "c.txt")
print(moved.name, (base / "a.txt").exists(), (base / "c.txt").exists())
(base / "c.txt").replace(base / "b.txt")
print(sorted(x.name for x in base.iterdir()), (base / "b.txt").read_text())
(base / "b.txt").unlink()
(base / "b.txt").unlink(missing_ok=True)
for action in ["touch", "mkdir", "unlink", "rmdir", "read"]:
    try:
        if action == "touch":
            (base / "deep" / "er" / "c").touch(exist_ok=False)
        elif action == "mkdir":
            base.mkdir()
        elif action == "unlink":
            (base / "none").unlink()
        elif action == "rmdir":
            (base / "deep").rmdir()
        else:
            (base / "none").read_text()
    except OSError as error:
        print(type(error).__name__, str(error).replace(str(base), "BASE"))
try:
    (base / "deep" / "er" / "c").read_text(encoding="klingon")
except LookupError as error:
    print("LookupError", error)
(base / "deep" / "er" / "c").unlink()
(base / "deep" / "er").rmdir()
(base / "deep").rmdir()
base.rmdir()
print(base.exists(), Path("/dev/null").is_char_device(), Path("/").is_mount(), Path("/").resolve())
print(Path("x").absolute() == Path.cwd() / "x", Path("~").expanduser() == Path.home())

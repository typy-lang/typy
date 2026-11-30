# typy-test: LIB-35
# typy-expect: accepted
# typy-output: architecture-dependent
# `/` is a mount point. The emulator that runs the other architecture's build, qemu with
# `-L`, maps `/` to that architecture's system root, where `/` and `/..` are two directories
# of one file system, so this test is compared with CPython only on a machine of the
# architecture it is built for.
from os import path
from pathlib import Path

print(path.ismount("/"), Path("/").is_mount())

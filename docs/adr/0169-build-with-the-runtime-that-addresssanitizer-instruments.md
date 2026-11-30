# ADR-0169: Build with the runtime that AddressSanitizer instruments

## Status

Accepted

## Date

2026-11-29

## Context

CLI-35 asks that `--sanitize address` build a program with the
AddressSanitizer runtime, which reports invalid memory use and leaks.
TyPy's own code is memory-safe (NFR-07), so what such a build finds is in
the code a program calls: a C library it reaches through `ctypes`, memory
it allocates and frees through C, and the runtime itself.

The conformance suite already runs every accepted program under
AddressSanitizer on Linux (OI-16). `scripts/build-runtime.sh` builds the
runtime for the host with `-Zsanitizer=address`, through the pinned
nightly toolchain, and stages it in `lib/typy-asan/<triple>/`. The suite
links a program's object with that archive and `cc -fsanitize=address`,
which brings GCC's AddressSanitizer library with LeakSanitizer. The
program's generated code is not instrumented.

macOS on Apple silicon has no LeakSanitizer, and no instrumented runtime is
built there. A static musl executable cannot load AddressSanitizer's
library.

## Options considered

1. **Link the instrumented runtime archive, as the conformance suite
   does.** Every access of the runtime is checked, and every allocation
   and free of the program and its C libraries, with leaks reported at
   exit. The release archive ships the instrumented runtime for its Linux
   host.
2. **Link the plain runtime with `-fsanitize=address` only.** Allocations,
   frees and leaks are checked, but not the runtime's own accesses, and
   nothing more is shipped.
3. **Also instrument the generated code** with LLVM's AddressSanitizer
   pass. It checks what TyPy's memory safety already rules out, and the
   frame instances and immortal objects of generated code would need
   their own handling.

## Decision

Option 1.

- `typy build` and `typy run` take `--sanitize address`. The build links
  `lib/typy-asan/<triple>/libtypy_runtime.a`, after the version check of
  any archive, with `-fsanitize=address`; a missing archive is E0703 with
  its path.
- It builds for the host's Linux target with the GNU C library,
  `x86_64-unknown-linux-gnu` or `aarch64-unknown-linux-gnu`. Every other
  build is wrong usage, with its reason:

  | Build | Reason |
  | --- | --- |
  | Another target | The archive is built for the host alone |
  | A macOS host | No runtime is built with AddressSanitizer there (CLI-39, planned for 1.0) |
  | `--lib` | A library would need its host to load AddressSanitizer first |
  | `-C inline-runtime=yes` | The runtime's bitcode is not built with AddressSanitizer |

- A report ends the program with AddressSanitizer's status, 1, and its
  summary on standard error. With `-g` its frames name the program's
  Python lines, such as `forget leaks.py:11` (ADR-0168).
- The choice joins the key of `typy run`'s cache. The release archive of a
  Linux host ships the instrumented runtime of that host, and its check
  runs a program with the option.

## Consequences

- A leak through a C library, a double free or a use after free of C
  memory, and an invalid access by the runtime are reported with the
  frames that reach them.
- An out-of-bounds access inside a C library is found only when that
  library is built with AddressSanitizer too.
- LeakSanitizer looks for addresses in memory when the program ends, so
  a block whose address is still in a register, on the stack or in an
  object at that moment is not reported. TyPy holds an address from
  `ctypes` as a tagged `int`, which hides it, but a copy left behind by
  the call can keep it.
- The release archive of a Linux host grows by the instrumented runtime,
  about 9 MB.
- A sanitized program runs slower and uses more memory. On 2026-11-29 the
  benchmark's binarytrees took 3.4 times as long and dicts 6.8 times,
  since every allocation and every access of the runtime is checked.

## Related requirements

CLI-35, CLI-39, NFR-07, OI-16, ADR-0006, ADR-0168.

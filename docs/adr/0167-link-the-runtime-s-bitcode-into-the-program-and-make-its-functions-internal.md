# ADR-0167: Link the runtime's bitcode into the program and make its functions internal

## Status

Accepted

## Date

2026-11-29

## Context

CLI-31 asks for `-C inline-runtime=yes`, which links the runtime into the
program as LLVM bitcode so the optimiser inlines it, off by default
(ADR-0104). A build links the runtime archive, `libtypy_runtime.a`, which
the `runtime` profile compiles once with link-time optimisation. The
program's code calls each runtime function through a symbol, so the
optimiser never sees inside one. A `len()` of a list, a dict lookup or the
release of a string stays a call.

The experiment X10 of the research note on command lines linked the
runtime's bitcode into each benchmark program, made the runtime's
definitions internal and ran the `O2` pipeline over the whole. The
benchmark ran 6 percent faster as the geometric mean, and each build took
1.95 to 3.70 seconds instead of 0.06 to 0.17.

Three facts shape how it is done:

- `rustc` writes the whole runtime with `core` as one bitcode module when
  it builds the staticlib with link-time optimisation. `compiler_builtins`
  is never part of it: the archive holds that crate as separate object
  files, which the link takes as it needs them.
- `rustc` 1.99.1 uses LLVM 23.1.1 and `typy` LLVM 23.1.6, so `typy` reads
  the bitcode `rustc` writes.
- The archive's `compiler_builtins` members name `rust_eh_personality` in
  their unwind tables, and the runtime defines it. A program object that
  makes it internal sends the linker to the archive's runtime member for
  it, and that member defines every runtime function a second time. The
  `cc -r` step of a static library takes such a member for `cbrt`, so the
  build fails with duplicate symbols.

## Options considered

1. **Bitcode beside each archive, linked in at code generation.**
   `scripts/build-runtime.sh` writes `libtypy_runtime.bc` beside each
   archive from the same `rustc` run. `typy` links it into the program's
   module before the optimisation pipeline, and makes the runtime's
   functions internal.
2. **Link-time optimisation in the system linker.** `typy` writes bitcode
   and the linker optimises it with the runtime's. This needs `lld` or the
   gold plugin of LLVM 23 on the user's machine, and `typy` links with
   whatever `cc` is installed.
3. **The bitcode inside the `typy` executable.** Nothing to install beside
   the archives, but the executable grows by about 6 MB for each target and
   each runtime flavour, also for users who never ask for the option.

## Decision

Option 1.

- `scripts/build-runtime.sh` passes `--emit=link,llvm-bc=PATH` to the
  `cargo rustc` run of each profile and target, so the archive and its
  bitcode are one build of the runtime, and stages `libtypy_runtime.bc`
  beside `libtypy_runtime.a`. The release archive ships both, and its
  check builds a program with the option.
- `BuildRequest::with_inline_runtime` carries the option. The driver asks
  `RuntimeArchive::bitcode()` for the file beside the archive the build
  links, the size-optimised one for `-Os` and `-Oz`, after the archive's
  version check, which stands for the bitcode's. A missing file is E0703
  with its path.
- Code generation emits the program and links the bitcode into its module
  with the program's triple and data layout. It then makes internal each
  function and variable of the runtime the bitcode defines, those whose
  names start with `typy_rt_`. The pipeline of the build's level then runs
  over the whole module, so the optimiser inlines runtime functions and
  drops those the program never calls.
- The runtime's other exports keep the linkage `rustc` gave them: `main`,
  which the C library's start calls, `rust_eh_personality` and
  `TYPY_RUNTIME_VERSION`. The archive is still linked for
  `compiler_builtins`, and since the program object defines everything
  those members name, the linker never takes the runtime's own member.
- The option joins the key of `typy run`'s cache. It applies to
  executables and to static and shared libraries alike.

## Consequences

- On 2026-11-29 the twelve benchmark programs ran 1.10 times as fast as
  the geometric mean at `-O2`, at a quarter of the report's main size. The
  largest gains were dicts 1.57, recursion 1.25 and strings 1.23, and the
  losses dispatch 0.89 and nbody 0.97. Every conformance program of a
  sample of 140 printed the same output both ways.
- A build of a benchmark program takes 3.0 to 4.2 seconds instead of 0.09
  to 0.23. The runtime functions a program reaches are optimised again on
  every build. A program that imports `datetime` took
  114 seconds instead of 63.
- The release archive grows by the bitcode: 3.7 MB for the speed runtime
  and 2.3 MB for the size runtime of each target.
- `rustc`'s LLVM must be one `typy`'s LLVM reads. A toolchain update that
  brings a newer LLVM to `rustc` before `inkwell` supports it fails the
  end-to-end tests of CLI-31, which build with the option.
- At `-O0` the runtime is not optimised again, and its machine code is
  generated at `-O0`, so it runs slower than the archive's; the option is
  meant for `-O2` and `-O3`.

## Related requirements

CLI-31, CLI-20, CLI-09, CLI-33, NFR-06, ADR-0100, ADR-0104.

# ADR-0178: Run CI as jobs side by side that keep the test caches

## Status

Accepted

## Date

2026-11-30

## Context

Each run of CI on a pull request had three jobs of 42 to 46 minutes. The
x86-64 job ran `make check-full`: every static check, then every test with
coverage, the conformance suite's sanitizer, other-architecture and
determinism passes included, each pass built with the instrumented
compiler. The AArch64 and macOS jobs ran every test and the same three
passes. A job started from nothing each time: CPython ran again for each
test and each oracle version, and each program was built again, though a
pull request usually reruns after a small fix.

The rules of `main` require one check, "Quality gate and package".

## Options considered

1. **Jobs side by side, with their caches kept.** A job of static checks;
   the tests with coverage but without the three passes; on each platform
   the tests and the passes in jobs of their own; each job keeps CPython's
   results and the result cache (ADR-0177) between its runs; an aggregate
   job named as the required check passes when every job passed.
2. **The same three jobs, with caches.** Reruns grow faster, but a first
   run takes as long as before.
3. **Fewer passes.** Faster, but it drops checks.

## Decision

Option 1.

- `changes` runs `scripts/changes.sh` against the base, and every other
  job reads its `light`.
- `Static checks` runs `make check-static`, or the light run of documents.
- `Tests with coverage and package` runs `make coverage SCOPE=quick`, every
  test but the three passes with line and branch coverage, which measured
  the same 97.5 percent of lines and 96.3 percent of branches as the full
  run on 2026-11-30, then `make dist` and `make bench`.
- `x86-64 passes`, `AArch64 tests` and `AArch64 passes` run on Linux, the
  passes with `make test-all SCOPE=passes` and the tests natively with
  `make test`; `macOS tests` and `macOS passes` run the same natively.
- Each test job restores `.tmp/ci-cache` from its last run of the branch and
  saves it when it ends, passed or not; `TYPY_CACHE_DIR` points the
  conformance harness at it, and coverage runs every program whatever it
  holds.
- `Quality gate and package` needs every job and passes when each passed,
  or was left out for documents alone, so the required check is unchanged.

## Consequences

- A run takes as long as its longest job, not the sum of what a job held,
  and a rerun on the same pull request builds only what changed.
- Each job builds the compiler for itself, so a run uses more runner time
  in all, which a public repository does not pay for.
- The three passes are measured for no coverage; the tests without them
  reach the same coverage.

## Related requirements

NFR-06, NFR-07, NFR-10, NFR-11, NFR-16, NFR-17, ADR-0176, ADR-0177.

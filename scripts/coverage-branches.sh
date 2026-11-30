#!/usr/bin/env bash
# Measures line and branch coverage of the compiler and runtime with the
# pinned nightly toolchain, which branch coverage needs, and fails below 96
# percent of either (NFR-11); `make coverage` and `make check-full` run it.
# The conformance harness is test code and is left out. The build has a target
# directory of its own, whose profiles a stable build would not match.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
# Coverage counts what the tests run, so every program is built and run again, whatever
# the conformance suite's result cache holds (ADR-0177).
export TYPY_RESULT_CACHE=off

target="${CARGO_TARGET_DIR:-target}"
coverage="${target}/coverage-branches"
# The tests find the runtime archives beside the compiler they build.
mkdir -p "${coverage}"
# cargo-llvm-cov cleans only a directory that carries the cache directory tag.
printf 'Signature: 8a477f597d28d172789f06886806bc55\n' > "${coverage}/CACHEDIR.TAG"
rm -rf "${coverage}/lib"
cp -r "${target}/lib" "${coverage}/lib"
# With `--quick`, the conformance passes that `make check-full` runs before a push, the
# sanitizers', the other architecture's and the determinism pass, are left out.
filter=()
if [ "${1:-}" = "--quick" ]; then
    filter=(-E 'not (test(/^sanitized::/) | test(/^other_architecture::/) | test(/^determinism::/))')
fi
report="$(CARGO_LLVM_COV_TARGET_DIR="${coverage}" cargo +nightly-2026-11-05 llvm-cov nextest \
    --workspace --locked --branch --status-level fail --final-status-level fail \
    --summary-only --color never --ignore-filename-regex 'typy-conformance/' "${filter[@]}")"
printf '%s\n' "${report}"
# cargo-llvm-cov has no branch threshold, so the TOTAL row is read: its tenth
# and thirteenth columns are the line and branch percentages.
printf '%s\n' "${report}" | awk '
    $1 == "TOTAL" {
        lines = $10 + 0; branches = $13 + 0; found = 1
        printf "coverage-branches: lines %.2f%%, branches %.2f%%, of 96%% each\n", lines, branches
        if (lines < 96 || branches < 96) exit 1
    }
    END { if (!found) exit 1 }'
# The raw profiles, about 900 MB, serve only the report above. A passing run
# deletes them; a failing one keeps them, so `cargo llvm-cov report` can show
# the lines and branches the tests missed.
find "${coverage}" -maxdepth 1 -name '*.profraw' -delete

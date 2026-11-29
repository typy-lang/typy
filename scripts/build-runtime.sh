#!/usr/bin/env bash
# Builds the runtime archives for each target the host builds for: the Linux
# targets on a Linux host and macOS on a Mac (ADR-0051, ADR-0055). The
# `runtime` profile, optimised for speed, gives the archive debug and
# `--release` builds link, and `runtime-small`, optimised for size, the one
# `--release-small` builds link (ADR-0100). Each is staged where a compiler in
# <target>/debug or <target>/release finds it, <target>/lib/typy/<triple>/ and
# <target>/lib/typy-small/<triple>/, as an installed compiler finds them in
# <prefix>/lib/. The copy under llvm-cov-target serves the compiler that
# `make coverage` builds there. Each archive has its runtime as LLVM bitcode
# beside it, `libtypy_runtime.bc`, which `-C inline-runtime=yes` links into the
# program (CLI-31, ADR-0167).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

target="${CARGO_TARGET_DIR:-target}"
host="$(rustc -vV | sed -n 's/^host: //p')"

# Copies the archive `built` to lib/typy`suffix`/`triple`/ in each staging
# directory, with the tools of both systems, and its bitcode beside it when it
# has one.
stage() {
    local built="$1" suffix="$2" triple="$3"
    for directory in "${target}" "${target}/llvm-cov-target"; do
        mkdir -p "${directory}/lib/typy${suffix}/${triple}"
        install -m 644 "${built}" "${directory}/lib/typy${suffix}/${triple}/libtypy_runtime.a"
        if [[ -f "${built%.a}.bc" ]]; then
            install -m 644 "${built%.a}.bc" \
                "${directory}/lib/typy${suffix}/${triple}/libtypy_runtime.bc"
        fi
    done
}

for triple in $(scripts/host-targets.sh); do
    for profile in runtime runtime-small; do
        built="${target}/${triple}/${profile}/libtypy_runtime"
        # The profile's link-time optimisation makes the bitcode the whole runtime, with
        # `core`, which only the C library completes.
        cargo rustc -p typy-runtime --profile "${profile}" --locked --crate-type staticlib \
            --target "${triple}" -- --emit="link,llvm-bc=${built}.bc"
        stage "${built}.a" "${profile#runtime}" "${triple}"
    done
done

# The runtime instrumented with AddressSanitizer, for the conformance suite's
# sanitizer run on Linux (NFR-07); macOS on Apple silicon has no leak
# detection, which the run needs. Rust's sanitizers need the pinned nightly
# toolchain; programs never link this archive. It is built for the host, whose
# programs the sanitizer run builds and runs.
if [[ "${host}" == *-linux-* ]]; then
    cargo +nightly-2026-11-05 rustc -p typy-runtime --profile runtime --locked \
        --crate-type staticlib --target "${host}" --target-dir "${target}/asan" \
        -- -Zsanitizer=address
    stage "${target}/asan/${host}/runtime/libtypy_runtime.a" "-asan" "${host}"
fi

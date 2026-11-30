#!/usr/bin/env bash
# Runs the gate of one commit: the checks that read the files the commit changes, and no
# others (ADR-0175). Every test of a change to the code runs, on the plain debug build; the
# coverage, the release builds of the suite and its three other passes run before a push
# (`make check-push`) and in CI (`make check-full`). With no change against HEAD, every check
# of this gate runs.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

mapfile -t changed < <(git diff --name-only HEAD --)

code=false
stdlib=false
runtime=false
docs=false
diagrams=false
tooling=false
conformance=()
for file in "${changed[@]}"; do
    case "${file}" in
        crates/typy-stdlib/*) code=true stdlib=true ;;
        crates/typy-runtime/* | crates/typy-codegen/*) code=true runtime=true ;;
        crates/* | fuzz/* | Cargo.toml | Cargo.lock | rust-toolchain*) code=true ;;
        tests/conformance/*) conformance+=("${file}") ;;
        docs/diagrams/*) docs=true diagrams=true ;;
        docs/* | *.md | mkdocs.yml) docs=true ;;
        Makefile | scripts/* | .githooks/* | .github/* | .devcontainer/* | about.*) tooling=true ;;
    esac
done
if [ "${#changed[@]}" -eq 0 ] || [ "${tooling}" = true ]; then
    code=true stdlib=true runtime=true docs=true diagrams=true
fi

targets=(sweep fmt-check ascii-check)
if [ "${code}" = true ] || [ "${docs}" = true ] || [ "${#conformance[@]}" -gt 0 ]; then
    targets+=(traceability)
fi
if [ "${docs}" = true ]; then
    targets+=(docs-lint docs)
fi
if [ "${diagrams}" = true ]; then
    targets+=(diagrams-check)
fi
if [ "${stdlib}" = true ]; then
    targets+=(stdlib-signatures)
fi
if [ "${code}" = true ]; then
    targets+=(unicode-tables-check format-cases-check stdlib-names-check errno-texts-check lint)
fi
if [ "${runtime}" = true ]; then
    targets+=(runtime-size)
fi
printf 'gate: %s\n' "${targets[*]}"
make --no-print-directory "${targets[@]}"

if [ "${code}" = true ]; then
    printf 'gate: every test but the coverage and the three extra passes of the suite\n'
    exec make --no-print-directory test-quick
fi
# A test of several modules is judged through its `main.py`; a file it no longer has is
# left out.
only=()
for file in "${conformance[@]}"; do
    directory="$(dirname "${file}")"
    if [ -f "${directory}/main.py" ] && [ "${directory}" != tests/conformance ]; then
        file="${directory}/main.py"
    fi
    if [ -f "${file}" ] && [[ "${file}" == *.py ]]; then
        only+=("${file}")
    fi
done
if [ "${#only[@]}" -gt 0 ]; then
    printf 'gate: the changed conformance tests: %s\n' "${only[*]}"
    TYPY_CONFORMANCE_ONLY="$(printf '%s\n' "${only[@]}" | sort -u)" \
        make --no-print-directory test-conformance
fi
if [ "${docs}" = true ]; then
    printf 'gate: the samples of the documentation\n'
    make --no-print-directory test-samples
fi

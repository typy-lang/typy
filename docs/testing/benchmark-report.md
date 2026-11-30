# TyPy benchmark report

| Field | Value |
| --- | --- |
| Document | TyPy benchmark report |
| Version | 0.5 |
| Status | Draft |
| Owner | typy-lang contributors |
| Last updated | 2026-11-29 |

## 1. Purpose

This report measures how fast TyPy's programs run, how much memory they
take, how long they take to build and how large they are, against the
languages a TyPy user would otherwise reach for: CPython and the other
compilers of Python, and C, C++, Rust, Go, Java and JavaScript. It builds on
the [test plan](test-plan.md), whose benchmark level it extends from the
budgets of NFR-03 to NFR-05 to a comparison across languages, and it gives
the figures that the performance work of later releases, such as stack
allocation (MEM-03), starts from.

The figures describe one machine on one day. They show where TyPy stands
and where it is slow, not a ranking of languages.

## 2. Method

### 2.1 Workloads

Twelve programs, each written once for each language, in the idiom of the
language and with the same algorithm, in `tests/bench/programs/`. Seven
come from the Benchmarks Game, adapted to TyPy's subset; five are the work a
Python program typically does.

| Workload | What it does | Main size |
| --- | --- | --- |
| nbody | Five bodies in orbit, advanced in steps: floating point, attributes | 4,000,000 steps |
| spectralnorm | The largest eigenvalue of an infinite matrix: floating point, lists | 2,000 |
| fannkuchredux | Flips of every permutation: integer lists | 10 |
| binarytrees | Many short-lived trees, allocated and freed: allocation | depth 16 |
| mandelbrot | Points of a grid in the Mandelbrot set, counted | 1,600 by 1,600 |
| fasta | DNA sequences, repeated and drawn from a generator, written out | 2,000,000 |
| knucleotide | Fragments of a generated sequence counted in a dictionary | 1,000,000 |
| strings | Joining, splitting, case, searching and replacing | 500,000 lines |
| dicts | Words counted in a dictionary, then ranked | 4,000,000 words |
| dispatch | Calls of a method through a base class | 50,000 rounds of 1,000 |
| recursion | The Fibonacci numbers by their definition | fib(36) |
| parser | Expressions written out, tokenized and evaluated | 150,000 |

The mandelbrot and knucleotide programs print counts rather than an image
or a sequence read from standard input, since TyPy 0.5 reads neither binary
output nor standard input this way; fasta writes its sequences, as in the
Benchmarks Game. Every program takes its size as its one argument.

### 2.2 Peers

| Peer | How it builds or runs a program |
| --- | --- |
| CPython 3.12 to 3.15 | Runs the Python source |
| PyPy 3.11 v7.3.23 | Runs the Python source with its JIT compiler |
| mypyc 2.4.1 | Compiles the Python source to a CPython 3.14 extension, which `python -c "import name"` runs |
| Cython 3.3.1 | Compiles the Python source, in pure Python mode, to a CPython 3.14 extension, run the same way |
| Nuitka 4.3.5 | Compiles the Python source to an executable that loads CPython 3.14 |
| Codon 0.20.6 | Compiles the Python source with `-release` |
| TyPy | Compiles the Python source with `--release` |
| C | `gcc -O2` and `clang -O2` |
| C++ | `g++ -std=c++20 -O2` |
| Rust | `rustc -C opt-level=3`, the optimisation of a Cargo release build |
| Go 1.27.4 | `go build` |
| Java (Temurin 25.0.5) | `javac`, then `java` with its JIT compiler |
| JavaScript (Node) | Runs the source |

The Python peers run the same source. Codon takes binarytrees from a copy,
`binarytrees.codon.py`, whose class declares its fields and names itself
unquoted in its annotations, which Codon needs and CPython 3.12 refuses; the
algorithm is the same. No peer gets flags beyond those above, such as
`-march=native`, so every program runs on any x86-64 machine, as TyPy's do.

### 2.3 Measures

`make bench-compare` runs `tests/bench/compare.py`, which for each peer and
each workload:

1. builds the program from a clean state, with caches of its own for Go and
   Nuitka, and records the build time and the size of what it built: the
   executable, the extension modules, the class files, or the source for a
   peer that runs it;
2. runs it at a small size and checks that its output is CPython 3.15's
   output, byte for byte; a peer whose output differs is not timed;
3. runs it three times at the main size, and once at a quarter and at half
   of it, for how its time grows.

Each run is pinned with `taskset`: to the same two cores when one job runs
at a time, and to a physical core of its own, both its hardware threads,
when `BENCH_LANES` runs several jobs at once; the machine table names the
cores, the jobs at once and the mode. With several lanes the peers of one
workload are timed in rounds (NFR-28): three rounds at the main size and one
at each scaling size. Every peer is built and checked first. Every run then
waits in one queue, each round's peers in an order turned by one from the
round before, and takes whichever lane frees first. The lanes stay busy
until the workload's last runs, so a slow peer never runs alone on a chip
that raises its clock for one busy core. Its output goes to `/dev/null`, and
`tests/bench/measure.c` forks it and reports its wall time
and its peak resident size from `wait4`. A JIT compiler's warm-up is part of
each run, since each run is a new process; startup is measured apart, as the
median of ten runs of a program that prints one line. `tests/bench/report.py`
writes the tables below from the raw figures. A peer that cannot build or
run a workload is listed with the reason.

### 2.4 Reproducing the figures

`make bench-peers` installs the peers the development image lacks, once, at
the versions above, each checked against its published checksum. `make
bench-compare` then builds the release compiler, runs every workload, which
takes about two hours one job at a time, and rewrites the results below.
`make bench-compare BENCH_LANES=3` runs in rounds of three jobs at once
in about 45 minutes, a quicker check. The lanes share the memory bus and
the last-level cache, and a busy chip lowers its clock, so on this laptop
its ratios against C differ from one job's by a median 8 percent
(section 4.7), and the figures below are measured one job at a time.
`make bench-agreement` compares the last run of each mode,
`.tmp/bench/results-alone.json` and `results-rounds.json`, and fails when
a ratio against C differs by more than 3 percent.
`make bench-compare BENCH_WORKLOADS="nbody dicts"` runs a subset, whose
figures replace the whole results section.

## 3. Results

<!-- results start -->

### Machine and versions

| Item | Value |
| --- | --- |
| Cpu | Intel(R) Core(TM) i5-10310U CPU @ 1.70GHz |
| Logical cpus | 8 |
| Kernel | 6.8.0-149-generic |
| Pinned cores | 2,3 |
| Jobs at once | 1 |
| Mode | one job at a time |
| Date | 2026-11-29 |
| Runs at the main size | 3 |
| CPython 3.12 | Python 3.12.16 |
| CPython 3.13 | Python 3.13.18 |
| CPython 3.14 | Python 3.14.10 |
| CPython 3.15 | Python 3.15.2 |
| PyPy | Python 3.11.15 (194f9f44b505, May 25 2026, 19:34:11) |
| mypyc | mypy 2.4.1 (compiled: yes) |
| Cython | Cython version 3.3.1 |
| Nuitka | 4.3.5 |
| Codon | 0.20.6 |
| TyPy | typy 0.12.0 |
| C (gcc) | gcc (Debian 14.2.0-19) 14.2.0 |
| C (clang) | Debian clang version 19.1.7 (3+b1) |
| C++ (g++) | g++ (Debian 14.2.0-19) 14.2.0 |
| Rust | rustc 1.99.1 (58cf8f9c3 2026-10-13) |
| Go | go version go1.27.4 linux/amd64 |
| Java | openjdk 25.0.5 2026-10-20 LTS |
| JavaScript (Node) | v26.13.0 |

### Summary

Each figure is the geometric mean, over the workloads the peer ran, of its
median time or its peak memory divided by that of C (gcc): 1.00 is as fast,
or as small, as C.

| Peer | Time against C (gcc) | Memory against C (gcc) | Workloads run | Startup (ms) |
| --- | --- | --- | --- | --- |
| CPython 3.12 | 25.43 | 5.92 | 12 of 12 | 20.7 |
| CPython 3.13 | 24.18 | 5.97 | 12 of 12 | 21.0 |
| CPython 3.14 | 22.63 | 5.78 | 12 of 12 | 14.4 |
| CPython 3.15 | 22.01 | 6.34 | 12 of 12 | 20.2 |
| PyPy | 3.31 | 30.68 | 12 of 12 | 26.1 |
| mypyc | 4.45 | 6.25 | 12 of 12 | 18.6 |
| Cython | 15.63 | 6.44 | 12 of 12 | 17.4 |
| Nuitka | 30.26 | 12.65 | 12 of 12 | 145.1 |
| Codon | 1.32 | 5.43 | 12 of 12 | 5.5 |
| TyPy | 4.14 | 1.13 | 12 of 12 | 0.6 |
| C (gcc) | 1.00 | 1.00 | 12 of 12 | 0.5 |
| C (clang) | 1.04 | 1.18 | 12 of 12 | 0.6 |
| C++ (g++) | 1.15 | 1.69 | 12 of 12 | 0.5 |
| Rust | 1.26 | 1.21 | 12 of 12 | 0.7 |
| Go | 1.32 | 1.85 | 12 of 12 | 1.4 |
| Java | 1.71 | 35.55 | 12 of 12 | 41.0 |
| JavaScript (Node) | 2.53 | 29.32 | 12 of 12 | 40.2 |

### nbody, size 4,000,000

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 1,000,000 (s) | At 2,000,000 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 22.0 | 21.4 to 22.0 | 88.39 | 11.2 | 5.505 | 10.7 | 0.00 | 4 |
| CPython 3.13 | 20.9 | 20.6 to 21.0 | 83.84 | 11.2 | 5.075 | 10.2 | 0.00 | 4 |
| CPython 3.14 | 20.9 | 20.9 to 21.5 | 83.79 | 11.1 | 5.337 | 10.8 | 0.00 | 4 |
| CPython 3.15 | 21.8 | 21.3 to 22.6 | 87.31 | 12.1 | 5.297 | 10.9 | 0.00 | 4 |
| PyPy | 1.154 | 1.142 to 1.169 | 4.63 | 59.1 | 0.302 | 0.553 | 0.00 | 4 |
| mypyc | 0.796 | 0.784 to 0.826 | 3.19 | 12.2 | 0.237 | 0.429 | 4.70 | 583 |
| Cython | 32.6 | 31.6 to 33.1 | 130.68 | 12.2 | 7.865 | 15.6 | 4.99 | 1347 |
| Nuitka | 48.0 | 47.2 to 48.8 | 192.67 | 26.0 | 11.8 | 23.4 | 8.76 | 384 |
| Codon | 0.368 | 0.367 to 0.380 | 1.47 | 8.9 | 0.094 | 0.186 | 8.13 | 134 |
| TyPy | 1.016 | 0.996 to 1.059 | 4.08 | 1.6 | 0.283 | 0.506 | 0.14 | 231 |
| C (gcc) | 0.249 | 0.248 to 0.273 | 1.00 | 1.5 | 0.064 | 0.122 | 0.08 | 16 |
| C (clang) | 0.257 | 0.256 to 0.259 | 1.03 | 1.9 | 0.063 | 0.130 | 0.11 | 16 |
| C++ (g++) | 0.253 | 0.252 to 0.266 | 1.01 | 3.5 | 0.063 | 0.127 | 0.39 | 16 |
| Rust | 0.181 | 0.171 to 0.184 | 0.73 | 1.9 | 0.045 | 0.089 | 0.17 | 4465 |
| Go | 0.361 | 0.349 to 0.411 | 1.45 | 1.9 | 0.087 | 0.170 | 4.36 | 2320 |
| Java | 0.418 | 0.414 to 0.428 | 1.67 | 43.7 | 0.176 | 0.253 | 0.57 | 3 |
| JavaScript (Node) | 0.547 | 0.523 to 0.561 | 2.19 | 53.9 | 0.171 | 0.287 | 0.00 | 3 |

### spectralnorm, size 2,000

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 1,000 (s) | At 1,414 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 39.5 | 39.3 to 40.2 | 228.23 | 11.4 | 9.753 | 18.6 | 0.00 | 1 |
| CPython 3.13 | 34.6 | 34.4 to 35.0 | 200.37 | 11.3 | 8.864 | 17.3 | 0.00 | 1 |
| CPython 3.14 | 27.0 | 26.9 to 27.1 | 156.33 | 11.2 | 6.973 | 13.8 | 0.00 | 1 |
| CPython 3.15 | 26.4 | 25.4 to 27.3 | 152.79 | 12.1 | 5.907 | 12.4 | 0.00 | 1 |
| PyPy | 1.130 | 1.104 to 1.148 | 6.53 | 59.0 | 0.298 | 0.590 | 0.00 | 1 |
| mypyc | 2.734 | 2.690 to 2.748 | 15.81 | 12.1 | 0.739 | 1.493 | 4.62 | 548 |
| Cython | 26.9 | 26.4 to 27.3 | 155.66 | 12.4 | 6.826 | 13.2 | 4.02 | 1073 |
| Nuitka | 43.6 | 40.5 to 44.8 | 252.44 | 25.9 | 10.8 | 20.6 | 8.42 | 351 |
| Codon | 0.249 | 0.248 to 0.254 | 1.44 | 9.1 | 0.066 | 0.131 | 7.96 | 130 |
| TyPy | 1.780 | 1.743 to 1.873 | 10.29 | 1.8 | 0.441 | 0.898 | 0.14 | 235 |
| C (gcc) | 0.173 | 0.172 to 0.175 | 1.00 | 2.0 | 0.044 | 0.096 | 0.09 | 16 |
| C (clang) | 0.169 | 0.165 to 0.175 | 0.98 | 1.9 | 0.043 | 0.081 | 0.11 | 16 |
| C++ (g++) | 0.171 | 0.169 to 0.175 | 0.99 | 3.6 | 0.044 | 0.087 | 0.40 | 17 |
| Rust | 0.200 | 0.199 to 0.213 | 1.16 | 2.0 | 0.050 | 0.095 | 0.19 | 4462 |
| Go | 0.250 | 0.246 to 0.252 | 1.45 | 2.0 | 0.062 | 0.116 | 3.99 | 2320 |
| Java | 0.312 | 0.301 to 0.330 | 1.80 | 43.2 | 0.123 | 0.174 | 0.54 | 1 |
| JavaScript (Node) | 0.424 | 0.422 to 0.433 | 2.45 | 53.2 | 0.140 | 0.225 | 0.00 | <1 |

### fannkuchredux, size 10

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 8 (s) | At 9 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 7.142 | 7.085 to 7.285 | 39.01 | 11.0 | 0.073 | 0.643 | 0.00 | 1 |
| CPython 3.13 | 7.696 | 7.492 to 8.013 | 42.03 | 11.0 | 0.074 | 0.669 | 0.00 | 1 |
| CPython 3.14 | 6.684 | 6.634 to 6.711 | 36.51 | 10.6 | 0.066 | 0.578 | 0.00 | 1 |
| CPython 3.15 | 7.472 | 7.359 to 7.504 | 40.81 | 11.9 | 0.070 | 0.634 | 0.00 | 1 |
| PyPy | 0.939 | 0.849 to 0.948 | 5.13 | 59.0 | 0.047 | 0.101 | 0.00 | 1 |
| mypyc | 3.355 | 3.339 to 3.387 | 18.32 | 11.9 | 0.043 | 0.294 | 4.79 | 549 |
| Cython | 5.827 | 5.642 to 6.373 | 31.82 | 12.0 | 0.069 | 0.573 | 3.75 | 835 |
| Nuitka | 8.648 | 7.506 to 9.341 | 47.23 | 26.0 | 0.207 | 0.787 | 9.90 | 338 |
| Codon | 0.246 | 0.242 to 0.247 | 1.34 | 8.9 | 0.008 | 0.026 | 7.78 | 110 |
| TyPy | 1.068 | 1.031 to 1.071 | 5.83 | 1.8 | 0.009 | 0.083 | 0.21 | 213 |
| C (gcc) | 0.183 | 0.182 to 0.189 | 1.00 | 1.4 | 0.002 | 0.016 | 0.06 | 16 |
| C (clang) | 0.227 | 0.223 to 0.230 | 1.24 | 1.9 | 0.003 | 0.019 | 0.09 | 16 |
| C++ (g++) | 0.240 | 0.237 to 0.240 | 1.31 | 3.5 | 0.003 | 0.022 | 0.48 | 17 |
| Rust | 0.229 | 0.226 to 0.233 | 1.25 | 1.9 | 0.003 | 0.023 | 0.17 | 4436 |
| Go | 0.232 | 0.227 to 0.260 | 1.27 | 2.0 | 0.003 | 0.022 | 4.71 | 2319 |
| Java | 0.378 | 0.355 to 0.420 | 2.06 | 42.9 | 0.045 | 0.074 | 0.61 | 2 |
| JavaScript (Node) | 0.722 | 0.646 to 0.772 | 3.94 | 51.4 | 0.038 | 0.098 | 0.00 | 1 |

### binarytrees, size 16

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 14 (s) | At 15 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 7.748 | 7.489 to 8.154 | 20.95 | 31.2 | 1.107 | 2.394 | 0.00 | 1 |
| CPython 3.13 | 5.991 | 5.963 to 6.040 | 16.20 | 35.2 | 0.902 | 2.030 | 0.00 | 1 |
| CPython 3.14 | 5.335 | 5.193 to 5.554 | 14.42 | 34.8 | 0.833 | 1.797 | 0.00 | 1 |
| CPython 3.15 | 5.496 | 5.301 to 5.628 | 14.86 | 36.0 | 0.899 | 1.903 | 0.00 | 1 |
| PyPy | 0.937 | 0.908 to 0.993 | 2.53 | 94.9 | 0.221 | 0.224 | 0.00 | 1 |
| mypyc | 0.778 | 0.758 to 0.779 | 2.10 | 28.1 | 0.166 | 0.330 | 4.82 | 553 |
| Cython | 3.492 | 3.289 to 4.050 | 9.44 | 36.2 | 0.687 | 1.537 | 3.91 | 912 |
| Nuitka | 4.546 | 4.187 to 5.365 | 12.29 | 48.1 | 0.989 | 1.921 | 9.84 | 335 |
| Codon | 0.359 | 0.347 to 0.406 | 0.97 | 23.6 | 0.080 | 0.213 | 7.29 | 106 |
| TyPy | 1.254 | 1.227 to 1.352 | 3.39 | 13.6 | 0.254 | 0.497 | 0.13 | 205 |
| C (gcc) | 0.370 | 0.339 to 0.376 | 1.00 | 9.5 | 0.071 | 0.139 | 0.19 | 20 |
| C (clang) | 0.368 | 0.358 to 0.392 | 1.00 | 9.9 | 0.069 | 0.142 | 0.09 | 16 |
| C++ (g++) | 0.417 | 0.410 to 0.427 | 1.13 | 11.5 | 0.085 | 0.160 | 0.95 | 40 |
| Rust | 0.426 | 0.418 to 0.433 | 1.15 | 9.9 | 0.086 | 0.165 | 0.15 | 4437 |
| Go | 0.460 | 0.459 to 0.532 | 1.24 | 13.5 | 0.074 | 0.178 | 4.05 | 2319 |
| Java | 0.198 | 0.187 to 0.207 | 0.53 | 190.5 | 0.082 | 0.120 | 0.59 | 3 |
| JavaScript (Node) | 0.291 | 0.283 to 0.292 | 0.79 | 100.3 | 0.102 | 0.141 | 0.00 | <1 |

### mandelbrot, size 1,600

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 800 (s) | At 1,131 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 6.461 | 6.456 to 6.983 | 25.47 | 11.2 | 1.616 | 3.244 | 0.00 | <1 |
| CPython 3.13 | 6.969 | 6.429 to 7.777 | 27.48 | 11.0 | 1.657 | 3.283 | 0.00 | <1 |
| CPython 3.14 | 6.853 | 6.675 to 6.903 | 27.02 | 10.5 | 1.637 | 3.499 | 0.00 | <1 |
| CPython 3.15 | 6.917 | 6.667 to 6.926 | 27.27 | 11.9 | 2.267 | 4.042 | 0.00 | <1 |
| PyPy | 0.977 | 0.894 to 1.054 | 3.85 | 58.6 | 0.247 | 0.463 | 0.00 | <1 |
| mypyc | 0.376 | 0.360 to 0.380 | 1.48 | 11.9 | 0.105 | 0.200 | 4.70 | 524 |
| Cython | 0.350 | 0.348 to 0.355 | 1.38 | 11.9 | 0.106 | 0.220 | 3.01 | 564 |
| Nuitka | 12.3 | 12.1 to 12.9 | 48.30 | 26.0 | 3.244 | 6.488 | 10.31 | 326 |
| Codon | 0.198 | 0.196 to 0.202 | 0.78 | 8.9 | 0.057 | 0.102 | 7.30 | 106 |
| TyPy | 0.230 | 0.227 to 0.272 | 0.91 | 1.6 | 0.069 | 0.137 | 0.11 | 200 |
| C (gcc) | 0.254 | 0.250 to 0.256 | 1.00 | 1.5 | 0.066 | 0.129 | 0.06 | 16 |
| C (clang) | 0.274 | 0.273 to 0.275 | 1.08 | 1.9 | 0.068 | 0.135 | 0.09 | 16 |
| C++ (g++) | 0.263 | 0.251 to 0.265 | 1.04 | 1.5 | 0.065 | 0.128 | 0.07 | 16 |
| Rust | 0.263 | 0.261 to 0.265 | 1.04 | 1.9 | 0.066 | 0.133 | 0.16 | 4435 |
| Go | 0.225 | 0.216 to 0.230 | 0.89 | 1.9 | 0.056 | 0.109 | 5.43 | 2302 |
| Java | 0.237 | 0.237 to 0.240 | 0.94 | 40.3 | 0.079 | 0.129 | 0.52 | <1 |
| JavaScript (Node) | 0.246 | 0.240 to 0.246 | 0.97 | 53.9 | 0.091 | 0.137 | 0.00 | <1 |

### fasta, size 2,000,000

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 500,000 (s) | At 1,000,000 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 5.344 | 5.291 to 5.348 | 19.85 | 11.2 | 1.335 | 2.637 | 0.00 | 2 |
| CPython 3.13 | 5.275 | 5.129 to 5.622 | 19.59 | 11.3 | 1.339 | 3.040 | 0.00 | 2 |
| CPython 3.14 | 5.582 | 5.540 to 5.815 | 20.73 | 10.9 | 1.321 | 2.651 | 0.00 | 2 |
| CPython 3.15 | 4.583 | 4.551 to 5.226 | 17.02 | 12.0 | 1.195 | 2.314 | 0.00 | 2 |
| PyPy | 0.811 | 0.802 to 0.839 | 3.01 | 67.6 | 0.242 | 0.436 | 0.00 | 2 |
| mypyc | 2.408 | 2.322 to 2.770 | 8.94 | 12.2 | 0.635 | 1.231 | 5.08 | 595 |
| Cython | 5.014 | 4.935 to 5.870 | 18.63 | 12.2 | 1.754 | 3.711 | 4.87 | 1168 |
| Nuitka | 7.611 | 7.537 to 8.606 | 28.27 | 26.1 | 1.888 | 3.579 | 13.65 | 356 |
| Codon | 1.034 | 1.030 to 1.075 | 3.84 | 9.9 | 0.250 | 0.530 | 8.62 | 118 |
| TyPy | 1.141 | 1.133 to 1.142 | 4.24 | 1.8 | 0.297 | 0.577 | 0.16 | 224 |
| C (gcc) | 0.269 | 0.263 to 0.272 | 1.00 | 1.2 | 0.071 | 0.150 | 0.07 | 16 |
| C (clang) | 0.246 | 0.245 to 0.278 | 0.91 | 1.6 | 0.066 | 0.126 | 0.10 | 16 |
| C++ (g++) | 0.303 | 0.298 to 0.310 | 1.13 | 3.4 | 0.078 | 0.164 | 0.67 | 22 |
| Rust | 0.279 | 0.277 to 0.292 | 1.04 | 2.0 | 0.070 | 0.132 | 0.27 | 4450 |
| Go | 0.398 | 0.355 to 0.404 | 1.48 | 6.2 | 0.090 | 0.173 | 5.23 | 2052 |
| Java | 0.504 | 0.478 to 0.507 | 1.87 | 43.1 | 0.208 | 0.295 | 0.75 | 3 |
| JavaScript (Node) | 0.885 | 0.861 to 0.890 | 3.29 | 123.1 | 0.276 | 0.468 | 0.00 | 2 |

### knucleotide, size 1,000,000

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 250,000 (s) | At 500,000 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 2.395 | 2.253 to 2.465 | 13.22 | 27.5 | 0.594 | 1.145 | 0.00 | 1 |
| CPython 3.13 | 2.381 | 2.215 to 2.524 | 13.14 | 27.8 | 0.569 | 1.166 | 0.00 | 1 |
| CPython 3.14 | 2.032 | 1.945 to 2.038 | 11.22 | 27.7 | 0.506 | 0.920 | 0.00 | 1 |
| CPython 3.15 | 1.687 | 1.638 to 1.715 | 9.31 | 28.6 | 0.446 | 0.841 | 0.00 | 1 |
| PyPy | 0.963 | 0.960 to 1.026 | 5.31 | 155.4 | 0.283 | 0.514 | 0.00 | 1 |
| mypyc | 1.135 | 1.043 to 1.180 | 6.27 | 28.7 | 0.293 | 0.557 | 5.97 | 582 |
| Cython | 1.301 | 1.288 to 1.325 | 7.18 | 29.1 | 0.337 | 0.646 | 4.68 | 1081 |
| Nuitka | 2.086 | 1.990 to 2.277 | 11.51 | 39.8 | 0.656 | 1.045 | 9.84 | 347 |
| Codon | 0.323 | 0.307 to 0.324 | 1.78 | 83.1 | 0.087 | 0.168 | 10.30 | 155 |
| TyPy | 1.140 | 1.108 to 1.151 | 6.29 | 16.4 | 0.278 | 0.575 | 0.18 | 284 |
| C (gcc) | 0.181 | 0.174 to 0.187 | 1.00 | 18.4 | 0.067 | 0.106 | 0.12 | 16 |
| C (clang) | 0.183 | 0.180 to 0.187 | 1.01 | 18.8 | 0.069 | 0.108 | 0.13 | 16 |
| C++ (g++) | 0.399 | 0.378 to 0.400 | 2.20 | 12.5 | 0.128 | 0.206 | 0.92 | 23 |
| Rust | 0.346 | 0.341 to 0.370 | 1.91 | 15.5 | 0.106 | 0.173 | 0.30 | 4498 |
| Go | 0.237 | 0.231 to 0.271 | 1.31 | 15.4 | 0.083 | 0.167 | 4.34 | 2351 |
| Java | 0.613 | 0.592 to 0.645 | 3.38 | 218.4 | 0.261 | 0.337 | 0.70 | 4 |
| JavaScript (Node) | 1.300 | 1.187 to 1.317 | 7.18 | 140.3 | 0.370 | 0.668 | 0.00 | 1 |

### strings, size 500,000

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 125,000 (s) | At 250,000 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 1.036 | 0.987 to 1.097 | 5.08 | 11.2 | 0.271 | 0.506 | 0.00 | <1 |
| CPython 3.13 | 0.886 | 0.865 to 0.894 | 4.34 | 11.2 | 0.229 | 0.449 | 0.00 | <1 |
| CPython 3.14 | 0.847 | 0.834 to 0.867 | 4.16 | 10.6 | 0.220 | 0.493 | 0.00 | <1 |
| CPython 3.15 | 0.866 | 0.861 to 0.875 | 4.25 | 12.0 | 0.233 | 0.457 | 0.00 | <1 |
| PyPy | 0.371 | 0.359 to 0.388 | 1.82 | 58.9 | 0.117 | 0.205 | 0.00 | <1 |
| mypyc | 0.576 | 0.554 to 0.580 | 2.82 | 12.0 | 0.151 | 0.333 | 4.79 | 540 |
| Cython | 0.701 | 0.687 to 0.707 | 3.44 | 12.2 | 0.193 | 0.353 | 3.25 | 686 |
| Nuitka | 0.925 | 0.902 to 0.960 | 4.53 | 25.8 | 0.374 | 0.553 | 9.13 | 322 |
| Codon | 0.242 | 0.221 to 0.244 | 1.18 | 9.8 | 0.057 | 0.117 | 9.32 | 154 |
| TyPy | 0.543 | 0.539 to 0.644 | 2.66 | 1.8 | 0.130 | 0.263 | 0.11 | 264 |
| C (gcc) | 0.204 | 0.202 to 0.214 | 1.00 | 1.5 | 0.047 | 0.101 | 0.07 | 16 |
| C (clang) | 0.135 | 0.134 to 0.137 | 0.66 | 1.9 | 0.033 | 0.062 | 0.12 | 16 |
| C++ (g++) | 0.305 | 0.299 to 0.310 | 1.49 | 3.5 | 0.078 | 0.139 | 0.61 | 21 |
| Rust | 0.348 | 0.340 to 0.356 | 1.71 | 2.0 | 0.087 | 0.162 | 0.39 | 4448 |
| Go | 0.319 | 0.306 to 0.335 | 1.57 | 7.0 | 0.079 | 0.156 | 4.27 | 2353 |
| Java | 0.544 | 0.536 to 0.561 | 2.67 | 195.0 | 0.285 | 0.375 | 0.58 | 2 |
| JavaScript (Node) | 0.832 | 0.813 to 0.878 | 4.08 | 54.2 | 0.236 | 0.444 | 0.00 | <1 |

### dicts, size 4,000,000

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 1,000,000 (s) | At 2,000,000 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 1.967 | 1.953 to 1.994 | 6.09 | 11.9 | 0.502 | 0.950 | 0.00 | <1 |
| CPython 3.13 | 1.967 | 1.894 to 1.973 | 6.09 | 12.2 | 0.459 | 0.908 | 0.00 | <1 |
| CPython 3.14 | 1.859 | 1.831 to 1.918 | 5.76 | 11.5 | 0.447 | 0.917 | 0.00 | <1 |
| CPython 3.15 | 1.837 | 1.805 to 1.842 | 5.69 | 12.6 | 0.468 | 0.953 | 0.00 | <1 |
| PyPy | 0.466 | 0.461 to 0.518 | 1.44 | 67.8 | 0.161 | 0.254 | 0.00 | <1 |
| mypyc | 1.308 | 1.233 to 1.409 | 4.05 | 12.9 | 0.328 | 0.636 | 5.03 | 547 |
| Cython | 1.778 | 1.758 to 1.813 | 5.51 | 13.0 | 0.421 | 0.839 | 3.37 | 715 |
| Nuitka | 2.311 | 2.294 to 2.350 | 7.16 | 25.8 | 0.639 | 1.246 | 8.39 | 326 |
| Codon | 0.369 | 0.364 to 0.374 | 1.14 | 10.5 | 0.096 | 0.186 | 8.36 | 118 |
| TyPy | 1.161 | 1.145 to 1.253 | 3.60 | 2.2 | 0.293 | 0.606 | 0.11 | 235 |
| C (gcc) | 0.323 | 0.321 to 0.323 | 1.00 | 2.1 | 0.075 | 0.145 | 0.08 | 16 |
| C (clang) | 0.296 | 0.293 to 0.297 | 0.92 | 2.4 | 0.077 | 0.150 | 0.10 | 16 |
| C++ (g++) | 0.289 | 0.279 to 0.290 | 0.89 | 4.0 | 0.069 | 0.140 | 0.99 | 31 |
| Rust | 0.431 | 0.429 to 0.437 | 1.34 | 2.5 | 0.105 | 0.218 | 0.34 | 4473 |
| Go | 0.332 | 0.330 to 0.374 | 1.03 | 7.1 | 0.083 | 0.170 | 4.17 | 2346 |
| Java | 0.358 | 0.355 to 0.360 | 1.11 | 163.8 | 0.151 | 0.228 | 0.65 | 3 |
| JavaScript (Node) | 0.674 | 0.650 to 0.700 | 2.09 | 54.3 | 0.198 | 0.384 | 0.00 | <1 |

### dispatch, size 50,000

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 12,500 (s) | At 25,000 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 3.885 | 3.851 to 4.179 | 32.15 | 11.4 | 1.099 | 1.975 | 0.00 | 1 |
| CPython 3.13 | 3.555 | 3.478 to 3.694 | 29.42 | 11.3 | 0.880 | 1.813 | 0.00 | 1 |
| CPython 3.14 | 4.125 | 4.070 to 4.201 | 34.14 | 10.9 | 1.009 | 2.026 | 0.00 | 1 |
| CPython 3.15 | 3.836 | 3.742 to 3.908 | 31.74 | 12.1 | 1.052 | 1.913 | 0.00 | 1 |
| PyPy | 0.356 | 0.351 to 0.358 | 2.94 | 58.5 | 0.110 | 0.182 | 0.00 | 1 |
| mypyc | 0.313 | 0.305 to 0.314 | 2.59 | 12.1 | 0.096 | 0.164 | 4.82 | 579 |
| Cython | 4.079 | 3.980 to 4.142 | 33.76 | 12.4 | 1.081 | 2.083 | 3.88 | 1030 |
| Nuitka | 5.930 | 5.846 to 6.116 | 49.07 | 26.0 | 1.641 | 3.079 | 8.74 | 361 |
| Codon | 0.067 | 0.066 to 0.068 | 0.56 | 9.1 | 0.020 | 0.036 | 7.82 | 130 |
| TyPy | 0.488 | 0.477 to 0.494 | 4.03 | 1.8 | 0.111 | 0.241 | 0.10 | 226 |
| C (gcc) | 0.121 | 0.116 to 0.123 | 1.00 | 1.6 | 0.030 | 0.061 | 0.06 | 16 |
| C (clang) | 0.192 | 0.187 to 0.208 | 1.59 | 2.0 | 0.048 | 0.091 | 0.09 | 16 |
| C++ (g++) | 0.122 | 0.118 to 0.125 | 1.01 | 3.5 | 0.030 | 0.059 | 0.64 | 18 |
| Rust | 0.133 | 0.131 to 0.134 | 1.10 | 2.0 | 0.034 | 0.067 | 0.17 | 4462 |
| Go | 0.129 | 0.125 to 0.131 | 1.07 | 2.0 | 0.032 | 0.064 | 4.37 | 2319 |
| Java | 0.375 | 0.364 to 0.375 | 3.10 | 44.9 | 0.134 | 0.202 | 0.57 | 3 |
| JavaScript (Node) | 0.190 | 0.180 to 0.194 | 1.58 | 53.5 | 0.070 | 0.111 | 0.00 | 1 |

### recursion, size 36

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 33 (s) | At 34 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 2.659 | 2.642 to 2.686 | 85.04 | 11.2 | 0.627 | 1.058 | 0.00 | <1 |
| CPython 3.13 | 2.305 | 2.294 to 2.343 | 73.72 | 11.0 | 0.559 | 0.886 | 0.00 | <1 |
| CPython 3.14 | 2.208 | 2.121 to 2.259 | 70.64 | 10.6 | 0.509 | 0.813 | 0.00 | <1 |
| CPython 3.15 | 2.030 | 1.958 to 2.044 | 64.92 | 11.9 | 0.479 | 0.795 | 0.00 | <1 |
| PyPy | 0.225 | 0.210 to 0.237 | 7.18 | 62.5 | 0.081 | 0.117 | 0.00 | <1 |
| mypyc | 0.129 | 0.128 to 0.130 | 4.12 | 12.0 | 0.040 | 0.058 | 4.53 | 522 |
| Cython | 1.421 | 1.287 to 1.598 | 45.45 | 11.9 | 0.374 | 0.570 | 2.77 | 554 |
| Nuitka | 2.321 | 2.289 to 2.326 | 74.24 | 26.0 | 0.677 | 0.927 | 9.50 | 314 |
| Codon | 0.047 | 0.044 to 0.049 | 1.51 | 9.0 | 0.014 | 0.024 | 7.26 | 106 |
| TyPy | 0.266 | 0.256 to 0.271 | 8.51 | 1.6 | 0.058 | 0.093 | 0.06 | 197 |
| C (gcc) | 0.031 | 0.030 to 0.032 | 1.00 | 1.5 | 0.009 | 0.012 | 0.07 | 16 |
| C (clang) | 0.042 | 0.041 to 0.047 | 1.35 | 1.9 | 0.011 | 0.017 | 0.08 | 16 |
| C++ (g++) | 0.033 | 0.031 to 0.033 | 1.05 | 1.5 | 0.009 | 0.012 | 0.09 | 16 |
| Rust | 0.043 | 0.040 to 0.043 | 1.38 | 1.9 | 0.010 | 0.015 | 0.13 | 4435 |
| Go | 0.076 | 0.075 to 0.077 | 2.42 | 1.9 | 0.017 | 0.029 | 4.17 | 2302 |
| Java | 0.085 | 0.081 to 0.087 | 2.72 | 39.7 | 0.034 | 0.046 | 0.50 | <1 |
| JavaScript (Node) | 0.230 | 0.221 to 0.233 | 7.35 | 51.3 | 0.083 | 0.108 | 0.00 | <1 |

### parser, size 150,000

| Peer | Median (s) | Fastest to slowest (s) | Against C (gcc) | Peak memory (MiB) | At 37,500 (s) | At 75,000 (s) | Build (s) | Size (KiB) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CPython 3.12 | 2.722 | 2.689 to 2.857 | 7.85 | 11.2 | 0.687 | 1.329 | 0.00 | 2 |
| CPython 3.13 | 2.984 | 2.717 to 3.145 | 8.60 | 11.3 | 0.763 | 1.457 | 0.00 | 2 |
| CPython 3.14 | 2.504 | 2.444 to 2.740 | 7.22 | 10.8 | 0.669 | 1.253 | 0.00 | 2 |
| CPython 3.15 | 2.572 | 2.554 to 2.969 | 7.42 | 11.9 | 0.694 | 1.363 | 0.00 | 2 |
| PyPy | 0.450 | 0.447 to 0.457 | 1.30 | 62.5 | 0.198 | 0.282 | 0.00 | 2 |
| mypyc | 1.049 | 0.986 to 1.142 | 3.03 | 12.1 | 0.251 | 0.499 | 5.17 | 597 |
| Cython | 2.253 | 2.216 to 2.324 | 6.49 | 12.4 | 0.565 | 1.158 | 4.85 | 1300 |
| Nuitka | 3.891 | 3.867 to 4.073 | 11.22 | 26.0 | 1.096 | 1.945 | 8.82 | 360 |
| Codon | 0.558 | 0.553 to 0.585 | 1.61 | 9.9 | 0.147 | 0.279 | 8.07 | 134 |
| TyPy | 1.318 | 1.306 to 1.348 | 3.80 | 2.0 | 0.328 | 0.641 | 0.17 | 256 |
| C (gcc) | 0.347 | 0.331 to 0.348 | 1.00 | 1.5 | 0.118 | 0.167 | 0.09 | 16 |
| C (clang) | 0.359 | 0.338 to 0.361 | 1.04 | 1.9 | 0.084 | 0.169 | 0.11 | 16 |
| C++ (g++) | 0.345 | 0.335 to 0.353 | 1.00 | 3.5 | 0.082 | 0.161 | 0.75 | 29 |
| Rust | 0.637 | 0.634 to 0.641 | 1.84 | 2.0 | 0.151 | 0.314 | 0.25 | 4445 |
| Go | 0.403 | 0.391 to 0.419 | 1.16 | 7.3 | 0.100 | 0.195 | 4.16 | 2314 |
| Java | 0.433 | 0.423 to 0.440 | 1.25 | 192.3 | 0.226 | 0.354 | 0.68 | 3 |
| JavaScript (Node) | 0.643 | 0.640 to 0.701 | 1.85 | 57.2 | 0.206 | 0.360 | 0.00 | 2 |

<!-- results end -->

## 4. Observations

These notes read the figures of 2026-11-29 above, measured one job at a
time on cores 2 and 3. TyPy was built from the code of 0.13 before its
version number was raised, so it names itself 0.12.0.

### 4.1 Where TyPy stands

TyPy's programs take 4.14 times as long as C's, as the geometric mean of
the twelve workloads, against 22.0 to 25.4 times for CPython 3.12 to
3.15. NFR-22 asks for 5 times by 0.12, NFR-23 for 3 times by 0.15 and
NFR-03 for 1.5 times by 1.0. Among the compilers of Python, Codon (1.32)
and PyPy (3.31) are faster, and mypyc (4.45), Cython in pure Python mode
(15.6) and Nuitka (30.3) are slower.

Every workload built with `--release` runs faster than with CPython 3.15,
from 0.033 of CPython's time for mandelbrot to 0.68 for knucleotide; the
geometric mean is 0.19 of CPython's time, as NFR-21 asks.

TyPy is closest to C on mandelbrot at 0.91 times, strings at 2.66,
binarytrees at 3.39 and dicts at 3.60. It is furthest on spectralnorm at
10.3, recursion at 8.51, knucleotide at 6.29 and fannkuchredux at 5.83.

### 4.2 What changed since 2026-11-24

| Workload | TyPy against C on 2026-11-24 | On 2026-11-29 |
| --- | --- | --- |
| mandelbrot | 1.20 | 0.91 |
| binarytrees | 3.58 | 3.39 |
| nbody | 4.27 | 4.08 |
| dicts | 3.39 | 3.60 |
| strings | 2.48 | 2.66 |
| dispatch | 3.80 | 4.03 |
| fannkuchredux | 5.58 | 5.83 |
| spectralnorm | 9.96 | 10.3 |
| fasta | 3.81 | 4.24 |
| recursion | 7.36 | 8.51 |
| knucleotide | 5.43 | 6.29 |

Most of these changes are smaller than the spread between two runs of one
job at a time, which section 4.7 measures on the peers that did not
change. To tell the rest apart, recursion, knucleotide and fasta were
built by the 0.12.0 release and by this code and run in turn on cores 2
and 3, three times each. recursion and knucleotide took the same time
with both, and fasta 8 to 12 percent longer with this code. The cause was
the runtime's read of a list's item, which built the type of the items
for each item since items of an open type came (TYP-25), so `str.join`
paid it for each part. Reading the item by its kind's code alone brought
fasta back to the time of 0.12.0 (OI-59); the figures above were measured
before that change.

### 4.3 Where the time goes now

spectralnorm and recursion stay furthest from C. Both spend their time
in calls of small functions on numbers, and both gained the most when
X10 let the optimiser inline the runtime (section 4.5): 1.25 and 1.29
times. The calls into the runtime that an archive compiled apart keeps
are the largest cost these figures point to.

### 4.4 Memory and building

TyPy's peak memory is 1.13 times C's as the geometric mean, the smallest
of the Python peers, which hold an interpreter or a runtime before the
program starts: 6.3 times for CPython 3.15, 6.2 for mypyc and 31 for
PyPy. knucleotide peaks at 16.4 MiB against C's 18.4 and CPython's 28.6,
and binarytrees at 13.6 MiB against C's 9.5. Its startup, 0.6 ms, is
that of C.

TyPy builds each workload in 0.14 seconds as the mean, near gcc's 0.09,
while the other compilers of Python take 3.9 to 9.6 seconds and Go 4.4
from a clean cache. Its executables are 231 KiB as the mean, against
16 KiB for C, since each holds the part of TyPy's runtime it uses,
linked statically; Rust's, built by `rustc` without stripping, are
4.3 MiB, and Go's 2.2 MiB.

### 4.5 Linking the runtime as bitcode

The X10 experiment of the
[research note on command lines](../research/compiler-command-lines.md)
linked the runtime into each program as LLVM bitcode, so the optimiser
could inline it. On 2026-11-23 the geometric mean fell from 5.29 to 4.96
times C's time, about 6 percent: recursion ran 1.29 times and
spectralnorm 1.25 times faster, and nbody 0.89 times as fast. One build
took 1.95 to 3.70 seconds instead of 0.06 to 0.17, since the runtime
functions a program reaches are optimised again on every build. Release
builds keep the archive, and `-C inline-runtime=yes` gives the bitcode as
an option since 0.13 (CLI-31, ADR-0167). Measured on 2026-11-29 at a
quarter of each main size, it made the programs 1.10 times as fast as the
geometric mean, from 0.89 for dispatch to 1.57 for dicts, with builds of
3.0 to 4.2 seconds.

### 4.6 What the figures do not show

The machine is a laptop processor whose clock follows its temperature and
the number of busy cores, so two runs of one program differ by a few
percent and now and then by much more (section 4.7); the fastest and
slowest of the three runs are given beside each median. Every program is
single threaded, and Java's and Node's figures include their JIT
compilers' warm-up, which a long-running server would not pay for each
request.

### 4.7 Timing in rounds

NFR-28 asks that the mode in rounds give each ratio against C within 3
percent of one job at a time. On 2026-11-29 both modes ran the twelve
workloads, the rounds first, and `make bench-agreement` compared them.
The run of one job at a time of 2026-11-24 gives the spread of that mode
itself, over the peers whose versions did not change since:

| Comparison of 180 ratios against C | Median | 90th percentile | Largest | Within 3% |
| --- | --- | --- | --- | --- |
| One job at a time, 2026-11-24 and 2026-11-29 | 5.7% | 21.7% | 36.6% | 36% |
| Rounds and one job at a time, 2026-11-29 | 8.2% | 21.3% | 65.8% | 23% |

As geometric means over the workloads, the rounds read TyPy 3.2 percent
lower than one job at a time, Rust 2.0, PyPy 4.9 and CPython 3.12 to 3.15
4.5 to 9.1 percent lower, and Codon 13 percent higher. The rounds keep
every lane busy, so no peer runs alone on a chip that raises its clock
for one busy core, but the lanes still share the last-level cache and the
memory bus, which slow interpreters and short compiled runs feel
differently.

One job at a time does not repeat within 3 percent on this laptop, so no
mode can agree with it that closely here. NFR-28 is planned for 1.0, to be
validated on a machine whose clock is fixed, once one job at a time
repeats within the bound there (OI-58). Until then the mode in rounds is a
quicker check, and the figures of this report are measured one job at a
time.

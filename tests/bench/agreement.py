#!/usr/bin/env python3
"""Checks that a run of tests/bench/compare.py in rounds agrees with one run one job at a time
(NFR-28): for each workload and each peer timed in both, the ratio of its median to C's in the
rounds may differ from the ratio one job at a time by 3 percent at most. Prints each ratio of
both runs and how far they differ, the largest difference last, and exits with 1 when any is
past the bound.

Usage: agreement.py [ALONE.json ROUNDS.json], .tmp/bench/results-alone.json and
results-rounds.json by default.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / ".tmp" / "bench"
BASELINE = "C (gcc)"
BOUND = 0.03


def ratios(path: Path) -> dict[tuple[str, str], float]:
    """Returns each peer's median against C's, by workload and peer, for the peers that ran."""
    results = json.loads(path.read_text())
    found: dict[tuple[str, str], float] = {}
    for workload, entry in results["workloads"].items():
        peers = entry["peers"]
        baseline = peers.get(BASELINE, {})
        if "median" not in baseline:
            continue
        for name, timed in peers.items():
            if name != BASELINE and "median" in timed:
                found[(workload, name)] = timed["median"] / baseline["median"]
    return found


def main() -> int:
    arguments = sys.argv[1:]
    alone_path, rounds_path = (
        (Path(arguments[0]), Path(arguments[1]))
        if len(arguments) == 2
        else (WORK / "results-alone.json", WORK / "results-rounds.json")
    )
    alone = ratios(alone_path)
    rounds = ratios(rounds_path)
    shared = sorted(alone.keys() & rounds.keys())
    if not shared:
        print("agreement: the two runs share no peer timed against C", file=sys.stderr)
        return 1
    print(f"{'workload':14} {'peer':20} {'alone':>8} {'rounds':>8} {'difference':>11}")
    worst = (0.0, shared[0])
    for key in shared:
        difference = rounds[key] / alone[key] - 1
        worst = max(worst, (abs(difference), key))
        workload, peer = key
        print(f"{workload:14} {peer:20} {alone[key]:8.3f} {rounds[key]:8.3f} {difference:+11.1%}")
    largest, (workload, peer) = worst
    print(f"largest difference: {largest:.1%}, {peer} on {workload}; the bound is {BOUND:.0%}")
    return 0 if largest <= BOUND else 1


if __name__ == "__main__":
    sys.exit(main())

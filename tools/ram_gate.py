"""Check a paired Windows benchmark for RAM, frame-time and coverage regressions.

Pass the two regular benchmark.py CSVs; the adjacent -memory.csv files are
required. Compare the same release scenario, machine, display, document and
settings. This checks files, not whether hardware conditions were identical.
"""
import argparse
import csv
import math
from pathlib import Path

MOTION = ("scroll", "zoom", "tiled_scroll")
PHASES = ("idle", *MOTION)
REQUIRED = {"idle": 90, **dict.fromkeys(MOTION, 300)}


def load(path):
    frames, coverage = {}, {}
    with path.open(encoding="utf-8", newline="") as f:
        for kind, *fields in csv.reader(f):
            if kind == "frame":
                phase, elapsed, *_ = fields
                ms = float(elapsed)
                if not math.isfinite(ms) or ms <= 0:
                    raise ValueError(f"{path}: invalid frame interval")
                frames.setdefault(phase, []).append(ms)
            elif kind == "coverage":
                phase, blank, preview = fields
                if phase in coverage or min(int(blank), int(preview)) < 0:
                    raise ValueError(f"{path}: invalid coverage record")
                coverage[phase] = int(blank), int(preview)
    for phase, count in REQUIRED.items():
        if len(frames.get(phase, ())) != count:
            raise ValueError(f"{path}: expected {count} frame intervals for {phase}")
    if any(phase not in coverage for phase in MOTION):
        raise ValueError(f"{path}: missing viewport coverage")
    peak = 0
    measured = set()
    memory = path.with_name(path.stem + "-memory.csv")
    with memory.open(encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f):
            phase = row["phase"]
            viewer, child, total, active = (int(row[k]) for k in (
                "viewer_private_ws", "worker_private_ws", "private_ws", "live_workers"))
            if viewer <= 0 or child < 0 or total != viewer + child:
                raise ValueError(f"{memory}: invalid memory sample")
            if phase in MOTION and (child == 0 or active == 0):
                raise ValueError(f"{memory}: missing isolated worker sample during {phase}")
            peak = max(peak, total)
            measured.add(phase)
    if any(phase not in measured for phase in PHASES):
        raise ValueError(f"{memory}: missing memory phases")
    return frames, coverage, peak


def pct(values, p):
    return sorted(values)[math.ceil(p * len(values)) - 1]


def compare(baseline, candidate, cap_bytes, max_regression):
    before, before_cov, baseline_peak = baseline
    after, after_cov, candidate_peak = candidate
    problems = []
    if candidate_peak >= cap_bytes:
        problems.append(f"private WS {candidate_peak / 1e6:.2f} MB is not below {cap_bytes / 1e6:g} MB")
    if candidate_peak > baseline_peak:
        problems.append("private WS peak regressed")
    for phase in PHASES:
        for p in (.5, .95, .99):
            old = pct(before[phase], p)
            new = pct(after[phase], p)
            if new > old * (1.0 + max_regression):
                problems.append(f"{phase} p{int(p * 100)}: {old:.2f} → {new:.2f} ms")
    for phase in MOTION:
        missing, previews = after_cov[phase]
        if missing:
            problems.append(f"{phase}: {missing} incomplete frames")
        if previews > before_cov[phase][1]:
            problems.append(f"{phase}: {previews} preview frames, baseline {before_cov[phase][1]}")
    return problems


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--cap-mb", type=float, default=10.0)
    parser.add_argument("--frame-tolerance-percent", type=float, default=0.0,
                        help="Explicit allowed p50/p95/p99 noise (default: no regression)")
    args = parser.parse_args()
    if not math.isfinite(args.cap_mb) or args.cap_mb <= 0:
        parser.error("--cap-mb must be a positive finite number")
    if not math.isfinite(args.frame_tolerance_percent) or args.frame_tolerance_percent < 0:
        parser.error("--frame-tolerance-percent must be finite and nonnegative")
    baseline, candidate = load(args.baseline), load(args.candidate)
    print(f"Peak private working set (viewer + workers): {baseline[2] / 1e6:.2f} → "
          f"{candidate[2] / 1e6:.2f} MB")
    problems = compare(baseline, candidate, args.cap_mb * 1e6, args.frame_tolerance_percent / 100)
    for reason in problems:
        print("FAIL:", reason)
    if not problems:
        print("PASS: RAM, coverage and frame-time gates")
    return int(bool(problems))


if __name__ == "__main__":
    raise SystemExit(main())

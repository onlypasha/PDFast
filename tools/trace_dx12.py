"""Run or summarize PDFast diagnostic DX12 frames. Requires tools/build_trace.py."""
import argparse
import csv
import json
import math
import os
from statistics import mean, median
import subprocess
import sys

from benchmark import ROOT, TARGET, percentile
from display_control import desktop

FOLDER = TARGET / "benchmarks"
CASES = {"empty": None, "text": "daily/text.pdf", "irs": "real/f1040--1960.pdf"}
COUNTS = {"warmup": 60, "idle": 90, "scroll": 300, "pause": 45,
          "zoom": 300, "settle": 60, "tiled_scroll": 300}
STAGES = "ui upload acquire encode submit cleanup present event_gap pacing".split()
COLUMNS = ["total", *STAGES, "gpu", "thread_cycles"]
PARTS = "command_encoder renderer_lock textures index_stage index_commit vertex_stage vertex_commit callbacks".split()


def parse(rows, empty):
    phases = list(COUNTS)[:2] if empty else list(COUNTS)
    expected = [phase for phase in phases for _ in range(COUNTS[phase])]
    if not (["done"] in rows and ["desktop", "true"] in rows and ["input_hz", "60"] in rows
            and any(r[:2] == ["gpu", "Dx12"] for r in rows)):
        raise ValueError("Incomplete or non-DX12 benchmark")
    frames = [r for r in rows if r[0] == "frame"]
    trace = [r for r in rows if r[0] == "trace"]
    details = [r for r in rows if r[0] == "detail"]
    if len(details) != len(expected):
        raise ValueError("Incomplete upload measurements")
    if len(trace) != len(expected) or len(frames) != len(expected):
        raise ValueError(f"Expected {len(expected)} frames, got {len(trace)} timestamps and {len(frames)} intervals")
    result = []
    for i, phase in enumerate(expected):
        r = trace[i]
        if r[1:3] != [str(i), phase] or frames[i][1] != phase or details[i][1] != str(i):
            raise ValueError(f"Lost frame alignment at {i}")
        v = dict(zip(COLUMNS, map(float, r[3:]), strict=True))
        v.update(zip(PARTS, map(float, details[i][2:]), strict=True))
        v["interval"] = float(frames[i][2])
        if not all(math.isfinite(n) and n >= 0 for n in v.values()):
            raise ValueError(f"Invalid timing at frame {i}")
        if abs(sum(v[k] for k in STAGES) - v["total"]) > .00001:
            raise ValueError(f"Stage sum mismatch at frame {i}")
        remainder = v["upload"] - sum(v[k] for k in PARTS)
        if remainder < -.00001 or v["total"] == 0 or v["interval"] == 0:
            raise ValueError(f"Invalid upload or interval at frame {i}")
        v["upload_other"] = round(max(0., remainder), 6)
        v["thread_cycles"] = int(v["thread_cycles"])
        v["cpu_work"] = round(sum(v[k] for k in ("ui", "upload", "encode", "cleanup")), 6)
        result.append(dict(frame=i, phase=phase, **v))
    if not any(v["gpu"] for v in result):
        raise ValueError("No GPU timestamp duration recorded")
    return result


def summarize(records):
    for phase in dict.fromkeys(r["phase"] for r in records):
        group = [r for r in records if r["phase"] == phase]
        total = sum(r["total"] for r in group)
        summary = dict(phase=phase, frames=len(group), fps=round(1000/mean(r["interval"] for r in group), 2))
        for key in ["interval", "total", "cpu_work", *STAGES, "gpu", "thread_cycles", *PARTS, "upload_other"]:
            values = [r[key] for r in group]
            summary[key + "_p50"] = round(median(values), 5)
            summary[key + "_p99"] = round(percentile(values, .99), 5)
            if key in STAGES:
                summary[key + "_pct"] = round(100 * sum(values) / total, 3)
        yield summary


def save(path, records):
    with path.open("w", newline="", encoding="utf8") as f:
        writer = csv.DictWriter(f, fieldnames=records[0])
        writer.writeheader()
        writer.writerows(records)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cases", choices=list(CASES), nargs="+")
    parser.add_argument("--local", action="store_true", help="Require primary display at 59+ Hz without RDP")
    parser.add_argument("--summarize", action="store_true", help="Validate saved traces without running PDFast")
    args = parser.parse_args()
    if args.local and args.summarize:
        parser.error("Cannot validate display of a past run")
    report = {}
    for case in args.cases:
        label = "trace30-" + case
        if not args.summarize:
            session = desktop()
            print("remote, Hz:", session, flush=True)
            if args.local and (session[0] or session[1] < 59):
                sys.exit("Local validation needs a local desktop with a 59+ Hz primary display")
            env = dict(os.environ, PDFAST_BENCH_PACED="1", PDFAST_BENCH_PRINT="1",
                       PDFAST_BENCH_FIND="brown fox")
            env.pop("PDFAST_BENCH_SWITCHES", None)
            command = [sys.executable, "-B", str(ROOT / "tools/benchmark.py"), "--desktop",
                       "--label", label, "--exe", str(TARGET / "release/pdfast-trace.exe")]
            if CASES[case]:
                command.extend([str(TARGET / CASES[case]), "--tabs", "8"])
            subprocess.run(command, env=env, check=True)
            if session != desktop():
                sys.exit("Display changed during capture")
        with (FOLDER / (label + "-default-1.csv")).open(encoding="utf8") as f:
            records = parse(list(csv.reader(f)), case == "empty")
        save(FOLDER / (label + "-frames.csv"), records)
        report[case] = records
        summary = list(summarize(records))
        save(FOLDER / (label + "-summary.csv"), summary)
        for row in summary:
            key = max(STAGES, key=lambda k: row[k + "_pct"])
            print(case, row["phase"], row["fps"], "FPS", key, row[key + "_pct"], "%")
    template = (ROOT / "tools/frame_trace.html").read_text(encoding="utf8")
    page = template.replace("__DATA__", json.dumps(report, separators=(",", ":"), allow_nan=False))
    (FOLDER / "frame-trace.html").write_text(page, encoding="utf8")


if __name__ == "__main__":
    main()

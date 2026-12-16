"""Compare text, scan, text and an empty window on the same Windows desktop."""
import argparse
import csv
import ctypes as ct
from ctypes import wintypes as wt
import hashlib
import os
from statistics import mean, median
import subprocess
import sys
import time

from benchmark import ROOT, TARGET, percentile

CASES = ("daily/text.pdf", "real/f1040--1960.pdf", "daily/text.pdf", None)
PHASES = ("idle", "scroll", "zoom", "tiled_scroll")


def desktop():
    user = ct.WinDLL("user32")
    user.GetDC.restype = wt.HDC
    user.ReleaseDC.argtypes = (wt.HWND, wt.HDC)
    caps = ct.WinDLL("gdi32").GetDeviceCaps
    caps.argtypes = (wt.HDC, ct.c_int)
    dc = user.GetDC(None)
    if not dc:
        raise OSError("GetDC failed")
    try:
        return bool(user.GetSystemMetrics(0x1000)), caps(dc, 116)
    finally:
        user.ReleaseDC(None, dc)


def probe():
    """Independent wait durations, not frame times of the PDFast swap chain."""
    flush = ct.WinDLL("dwmapi").DwmFlush
    path = TARGET / "benchmarks/display-waits.csv"
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", newline="") as f:
        writer = csv.writer(f)
        writer.writerow(["sleep_ms", "dwm_flush_ms"])
        for _ in range(100):
            start = time.perf_counter()
            time.sleep(1 / 60)
            wake = time.perf_counter()
            if flush() != 0:
                raise OSError("DwmFlush failed")
            end = time.perf_counter()
            writer.writerow([round((wake-start)*1000, 4), round((end-wake)*1000, 4)])


def summarize(stem, case):
    with stem.with_suffix(".csv").open(encoding="utf8") as f:
        log = list(csv.reader(f))
    with stem.with_name(stem.name + "-memory.csv").open() as f:
        samples = list(csv.DictReader(f))
    required = (["desktop", "true"], ["input_hz", "60"], ["done"])
    if not all(r in log for r in required) or not any(r[:2] == ["gpu", "Dx12"] for r in log):
        raise ValueError(f"Incomplete DX12 trace: {stem}")
    if case and not any(r[:2] == ["raster", "true"] for r in log):
        raise ValueError("Print simulation failed")
    for phase in PHASES if case else ("idle",):
        values = [float(r[2]) for r in log if r[:2] == ["frame", phase]]
        memory = [s for s in samples if s["phase"] == phase]
        if len(values) != (90 if phase == "idle" else 300) or not memory:
            raise ValueError(f"Incomplete samples: {stem} {phase}")
        if any(int(s["live_workers"]) != int(bool(case)) for s in memory):
            raise ValueError(f"Unexpected worker count: {stem} {phase}")
        yield dict(trace=stem.name, pdf=case or "empty", phase=phase,
                   frames=len(values), fps=round(1000 / mean(values), 2),
                   median_ms=round(median(values), 4), p99_ms=percentile(values, .99),
                   above_100ms=sum(v > 100 for v in values),
                   private_peak=max(int(s["private_ws"]) for s in memory))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--local", action="store_true", help="Require a local 59+ Hz desktop")
    parser.add_argument("--probe", action="store_true", help="Only measure timer and DWM waits")
    args = parser.parse_args()
    remote, hz = desktop()
    print(f"Remote session={remote}, primary display={hz} Hz", flush=True)
    if args.local and (remote or hz < 59):
        sys.exit("Local validation needs a local desktop with a 59+ Hz primary display")
    if args.probe:
        return probe()
    exe = TARGET / "release/pdfast.exe"
    with exe.open("rb") as binary:
        digest = hashlib.sha256()
        for chunk in iter(lambda: binary.read(65536), b""):
            digest.update(chunk)
        print("SHA256", digest.hexdigest(), flush=True)
    env = dict(os.environ, PDFAST_BENCH_PRINT="1", PDFAST_BENCH_PACED="1",
               PDFAST_BENCH_FIND="brown fox")
    env.pop("PDFAST_BENCH_SWITCHES", None)
    folder = TARGET / "benchmarks"
    for index, case in enumerate(CASES, 1):
        label = f"control30-{index}"
        cmd = [sys.executable, "-B", str(ROOT / "tools/benchmark.py"), "--desktop", "--label", label]
        if case:
            cmd.extend([str(TARGET / case), "--tabs", "8"])
        subprocess.run(cmd, env=env, check=True)
        if desktop() != (remote, hz):
            sys.exit("Display changed during capture")
    write_summary(folder)


def write_summary(folder):
    rows = [row for index, case in enumerate(CASES, 1)
            for row in summarize(folder / f"control30-{index}-default-1", case)]
    with (folder / "display-control.csv").open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=rows[0])
        writer.writeheader()
        writer.writerows(rows)
    for row in rows:
        print(row["trace"], row["phase"], row["fps"], "FPS", row["p99_ms"], "ms p99")


if __name__ == "__main__":
    main()

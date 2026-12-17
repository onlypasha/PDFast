"""A/B the isolated PDF worker on Linux with a synthetic scan; not a Windows RAM test.

Runs normal document open/display requests, never overrides worker resource limits.
Report per-tile latency and the child's peak RSS (VmHWM; not private WS).
Supply both release executables and the same fixture from daily_use.py.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import statistics
import struct
import subprocess
import time


def send(pipe, value):
    packet = json.dumps(value, separators=(",", ":")).encode()
    pipe.write(struct.pack("<I", len(packet)))
    pipe.write(packet)
    pipe.flush()


def read_exact(pipe, length):
    data = pipe.read(length)
    if len(data) != length:
        raise RuntimeError("Worker returned a short reply")
    return data


def peak_rss(pid):
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmHWM:"):
            return int(line.split()[1]) * 1024
    raise RuntimeError("Linux VmHWM is unavailable")


def display(pipe, out, tile):
    send(pipe, {"Display": tile})
    if read_exact(out, 1) != b"\1":
        raise RuntimeError(f"Render failed: {tile}")
    tag = struct.unpack("<H", read_exact(out, 2))[0]
    w, h = tile["size"]
    if tag == 1:
        n = 4
    elif tag == 0:
        n = w * h
    elif tag == 65535:
        n = w * h * 4
    elif tag & 0x8000:
        n = (tag & 0x7fff) * 1024
    else:
        stride = 1 if tag <= 256 else 2
        pitch = w * stride
        n = (h + (tag * 4 + pitch - 1) // pitch) * pitch
    if not 0 < n <= w * h * 4:
        raise RuntimeError("Unexpected payload length")
    return tag, read_exact(out, n)


PATTERNS = ("top", "up-down-rotations", "fit")


def run(exe, pdf, rounds, scenario):
    timings, tags = [], []
    digest = sha256()
    if scenario == "top":
        positions = [(0, (75, 40)), (0, (262, 130)), (0, (102, 339))]
    elif scenario == "up-down-rotations":
        positions = [(0, (73, 201)), (0, (75, 1660)), (0, (73, 201)),
                     (1, (1400, 73)), (2, (310, 500)), (3, (640, 85))]
    else:
        positions = [(0, (0, 0))]
    with subprocess.Popen([str(exe), "--pdfast-worker"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as worker:
        try:
            send(worker.stdin, {"size": len(pdf), "password": ""})
            worker.stdin.write(pdf)
            worker.stdin.flush()
            n = struct.unpack("<I", read_exact(worker.stdout, 4))[0]
            if not 0 < n <= 1 << 20:
                raise RuntimeError("Invalid metadata length")
            ready = json.loads(read_exact(worker.stdout, n)).get("Ready")
            if not ready or not ready[0]:
                raise RuntimeError("Could not open the fixture in the isolated worker")
            for q in range(rounds):
                for j, (turns, origin) in enumerate(positions):
                    full = [2229, 1715] if turns % 2 else [1715, 2229]
                    size = [512, 512]
                    if scenario == "fit":
                        full = size = [631, 820]
                    tile = dict(page=(q + j) % len(ready[0]), turns=turns,
                                filter="Original", full=full, origin=origin, size=size)
                    start = time.perf_counter_ns()
                    tag, pixels = display(worker.stdin, worker.stdout, tile)
                    timings.append((time.perf_counter_ns() - start) / 1e6)
                    tags.append(tag)
                    digest.update(struct.pack("<HI", tag, len(pixels)))
                    digest.update(pixels)
            peak = peak_rss(worker.pid)
            worker.stdin.close()
            if worker.wait(timeout=5) != 0:
                raise RuntimeError("Worker did not exit successfully")
        finally:
            if worker.poll() is None:
                worker.kill()
                worker.wait()
    return dict(peak_rss_bytes=peak, median_ms=statistics.median(timings),
                p95_ms=statistics.quantiles(timings, n=20, method="inclusive")[18]
                if len(timings) > 1 else timings[0],
                tags=tags, sha256=digest.hexdigest())


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("baseline", type=lambda p: Path(p).resolve(strict=True))
    ap.add_argument("candidate", type=lambda p: Path(p).resolve(strict=True))
    ap.add_argument("pdf", type=Path)
    ap.add_argument("--rounds", type=int, default=12, choices=range(1, 201))
    ap.add_argument("--repeat", type=int, default=5, choices=range(1, 21))
    args = ap.parse_args()
    if not Path("/proc/self/status").is_file():
        raise SystemExit("Run on Linux; Windows uses tools/benchmark.py")
    data = args.pdf.read_bytes()
    for case in PATTERNS:
        samples = ([], [])
        for i in range(args.repeat):
            # Alternate order to reduce thermal/cache bias.
            for j in (i % 2, 1 - i % 2):
                samples[j].append(run((args.baseline, args.candidate)[j], data, args.rounds, case))
            if samples[0][-1]["sha256"] != samples[1][-1]["sha256"]:
                raise SystemExit(f"{case}: rendered payloads differ")
        summary = [{k: statistics.median(v[k] for v in side)
                    for k in ("peak_rss_bytes", "median_ms", "p95_ms")} for side in samples]
        print(json.dumps(dict(scenario=case, baseline=summary[0], candidate=summary[1],
                              payload_sha256=samples[0][0]["sha256"])), flush=True)


if __name__ == "__main__":
    main()

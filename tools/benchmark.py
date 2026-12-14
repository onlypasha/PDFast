"""Windows benchmark driver. Requires Python 3.10+ with no third-party packages."""
import argparse
import csv
import ctypes as ct
from ctypes import wintypes as wt
import math
import os
from pathlib import Path
import statistics
import subprocess
import threading
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / 'target'


class Memory(ct.Structure):
    # PROCESS_MEMORY_COUNTERS_EX2 from the Windows SDK, psapi.h.
    _fields_ = [('cb', wt.DWORD), ('faults', wt.DWORD)] + [
        (field, ct.c_size_t) for field in (
            'peak_ws', 'ws', 'peak_paged', 'paged', 'peak_nonpaged', 'nonpaged',
            'page_file', 'peak_page_file', 'private_commit', 'private_ws',
        )
    ] + [('shared_commit', ct.c_uint64)]


def monitor(process, samples, phase):
    kernel = ct.WinDLL('kernel32', use_last_error=True)
    get_info = kernel.K32GetProcessMemoryInfo
    get_info.argtypes = (wt.HANDLE, ct.POINTER(Memory), wt.DWORD)
    get_info.restype = wt.BOOL
    counters = Memory()
    counters.cb = ct.sizeof(counters)
    start = time.perf_counter()
    while process.poll() is None:
        if get_info(int(process._handle), ct.byref(counters), counters.cb):
            samples.append((phase[0], time.perf_counter() - start, counters.private_ws,
                            counters.ws, counters.private_commit, counters.peak_ws))
        time.sleep(.025)


def percentile(data, q):
    return sorted(data)[math.ceil(q*len(data))-1]


def run(args, backend, iteration):
    env = os.environ.copy()
    if backend == 'default':
        env.pop('WGPU_BACKEND', None)
    else:
        env['WGPU_BACKEND'] = backend
    cmd = [str(args.exe.resolve()), '--benchmark']
    if args.pdf:
        cmd.append(str(args.pdf.resolve(strict=True)))
    name = f'{args.label}-{backend}-{iteration}'
    print(name, flush=True)
    samples, phase = [], ['starting']
    with tempfile.TemporaryDirectory(prefix="pdfast-") as sandbox:
        if args.desktop:
            env['PDFAST_BENCH_DESKTOP'] = sandbox
        else:
            env.pop('PDFAST_BENCH_DESKTOP', None)
        measure(cmd, env, phase, samples, name, args)


def measure(cmd, env, phase, samples, name, args):
    frames = {}
    with subprocess.Popen(cmd, env=env, text=True, stdout=subprocess.PIPE, encoding='utf-8') as proc:
        thread = threading.Thread(target=monitor, args=(proc, samples, phase))
        thread.start()
        lines = []
        for line in proc.stdout:
            lines.append(line)
            parts = line.strip().split(',')
            if parts[0] == 'phase':
                phase[0] = parts[1]
            elif parts[0] == 'frame':
                frames.setdefault(parts[1], []).append(float(parts[2]))
            elif parts[0] in ('gpu','result','error','coverage'):
                print(line.strip(), flush=True)
        thread.join()
        code = proc.wait()
    folder = TARGET / 'benchmarks'
    folder.mkdir(parents=True, exist_ok=True)
    (folder / (name+'.csv')).write_text(''.join(lines), encoding='utf-8')
    with (folder / (name+'-memory.csv')).open('w', newline='') as output:
        writer = csv.writer(output)
        writer.writerow(['phase','elapsed_s','private_ws','total_ws','private_commit','peak_total_ws'])
        writer.writerows(samples)
    required = {'idle':90}
    if args.pdf:
        required.update(scroll=300,zoom=300,tiled_scroll=300)
    if (code or (args.desktop and 'desktop,true\n' not in lines) or not any(s[2] for s in samples)
            or any(len(frames.get(key, [])) != n for key,n in required.items())):
        raise RuntimeError(f'No valid result (exit {code}, {len(samples)} memory samples). Check EX2 support and stdout.')
    print('phase          FPS  p50_ms  p95_ms  p99_ms  max_ms  >16.67  >20ms   RAM_med/peak_MB  total_med_MB')
    for key, ms in frames.items():
        if key in ('pause','warmup'):
            continue
        ram = [s[2]/1e6 for s in samples if s[0]==key]
        total = [s[3]/1e6 for s in samples if s[0]==key]
        if not ram:
            raise RuntimeError('Output was buffered. No memory samples for '+key)
        print(f'{key:13s} {1000/statistics.mean(ms):5.1f}  {statistics.median(ms):6.2f}  '
              f'{percentile(ms,.95):6.2f}  {percentile(ms,.99):6.2f}  {max(ms):6.2f}  '
              f'{sum(x>1000/60 for x in ms):6d}  {sum(x>20 for x in ms):5d}     '
              f'{statistics.median(ram):6.2f}/{max(ram):6.2f}        {statistics.median(total):6.2f}', flush=True)
    print('Private working set peak %.2f MB, total peak %.2f MB' %
          (max(s[2] for s in samples)/1e6, max(s[5] for s in samples)/1e6), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('pdf', nargs='?', type=Path)
    parser.add_argument('--exe', type=Path, default=TARGET/'release'/'pdfast.exe')
    parser.add_argument('--label', default='pdfast')
    parser.add_argument('--desktop', action='store_true', help='Enable forwarding and history in an isolated profile')
    parser.add_argument('--backend', nargs='+', choices=['default','dx12'], default=['default'])
    parser.add_argument('--repeat', type=int, default=1)
    args = parser.parse_args()
    for iteration in range(1, args.repeat+1):
        for backend in args.backend:
            run(args, backend, iteration)

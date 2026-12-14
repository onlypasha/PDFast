"""Measure the development-only Rust example at synchronized Windows checkpoints."""
import argparse
import csv
import ctypes as ct
from ctypes import wintypes as wt
import os
from statistics import median
import subprocess
import time

from benchmark import Memory, TARGET
from sample import make_pdf

DEFAULT_MODES = ('egui', 'pool', 'cache', 'document', 'tile', 'stages', 'gpu', 'storage',
                 'surface', 'native')
PDF_MODES = {'document', 'tile', 'stages', 'native'}
COUNTERS = ('heap_live', 'heap_peak', 'texture_count', 'pdf_texture', 'ui_texture',
            'gpu_allocated', 'gpu_reserved')
FIELDS = ('private_ws', 'total_ws', 'private_commit', *COUNTERS,
          'delta_private_ws', 'delta_heap', 'extra_heap_peak')


def read_memory(process):
    """Sample the held checkpoint, avoiding frame polling and partial transitions."""
    get_info = ct.WinDLL('kernel32', use_last_error=True).K32GetProcessMemoryInfo
    get_info.argtypes = (wt.HANDLE, ct.POINTER(Memory), wt.DWORD)
    get_info.restype = wt.BOOL
    m = Memory()
    m.cb = ct.sizeof(m)
    samples = []
    for _ in range(5):
        time.sleep(.005)
        if not get_info(int(process._handle), ct.byref(m), m.cb):
            raise ct.WinError(ct.get_last_error())
        if not m.private_ws or m.private_ws > m.ws:
            raise RuntimeError("This Windows version does not expose private working set via EX2")
        samples.append((m.private_ws, m.ws, m.private_commit))
    return [median(column) for column in zip(*samples)]


def run(mode, pages, iteration, directory):
    env = os.environ.copy()
    env['PDFAST_PROFILE_MODE'] = mode
    env['WGPU_BACKEND'] = 'dx12'
    if pages:
        path = directory / f'pages-{pages}.pdf'
        path.write_bytes(make_pdf(pages))
        env['PDFAST_PROFILE_FILE'] = str(path.resolve())
    exe = TARGET / 'release' / 'examples' / 'memory_profile.exe'
    records = []
    with subprocess.Popen([str(exe)], text=True, env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, creationflags=subprocess.CREATE_NO_WINDOW) as proc:
        try:
            for line in proc.stdout:
                label, *values = line.strip().split(',')
                if len(values) != len(COUNTERS):
                    raise ValueError(f'Unexpected checkpoint output {line!r}')
                if label != 'init':
                    ws, total, commit = read_memory(proc)
                    row = dict(mode=mode, pages=pages, run=iteration, stage=label,
                               private_ws=ws, total_ws=total, private_commit=commit,
                               **dict(zip(COUNTERS, map(int, values))))
                    # Committed DX12 textures can be absent from the suballocator report.
                    if not row['gpu_reserved'] and not row['gpu_allocated']:
                        row['gpu_reserved'] = row['gpu_allocated'] = None
                    previous = records[-1] if records else row
                    row['delta_private_ws'] = ws - previous['private_ws']
                    row['delta_heap'] = row['heap_live'] - previous['heap_live']
                    row['extra_heap_peak'] = max(0, row['heap_peak'] - previous['heap_live'])
                    records.append(row)
                proc.stdin.write('ok\n')
                proc.stdin.flush()
        finally:
            proc.stdin.close()
        if proc.wait() or len(records) < 2:
            raise RuntimeError(f'Incomplete profile for {mode} ({pages} pages)')
    phases = {r['stage']: r for r in records}
    if len(phases) != len(records) or records[0]['stage'] != 'baseline':
        raise RuntimeError('Duplicate checkpoint or missing baseline')
    if mode == 'native' and (phases['closed']['texture_count'] or any(
          not phases[name]['texture_count'] for name in ('fit', 'scrolled', 'tiled', 'tiled_scrolled'))):
        raise RuntimeError('Unexpected texture lifecycle')
    if mode in ('document', 'tile') and phases['released']['heap_live'] != phases['baseline']['heap_live']:
        raise RuntimeError('Unexpected retained Rust allocation after dropping document')
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--modes', nargs='+', choices=(*DEFAULT_MODES, 'dialog'), default=DEFAULT_MODES,
                        help='The optional dialog probe needs Cancel after 2 seconds.')
    parser.add_argument('--pages', nargs='+', type=int, default=[12, 100])
    parser.add_argument('--repeat', type=int, default=3)
    parser.add_argument('--label', default='components')
    args = parser.parse_args()
    if args.repeat < 1 or not all(10 <= n <= 100 for n in args.pages):
        parser.error('Use at least one repetition and 10 to 100 pages.')
    if not args.label.replace('-', '').replace('_', '').isalnum():
        parser.error('Use a simple label.')
    directory = TARGET / 'profiling'
    directory.mkdir(exist_ok=True)
    with (directory / f'{args.label}.csv').open('w', newline='') as raw, \
         (directory / f'{args.label}-median.csv').open('w', newline='') as summary:
        output = csv.DictWriter(raw, fieldnames=['mode', 'pages', 'run', 'stage', *FIELDS])
        summary_output = csv.DictWriter(summary, fieldnames=['mode', 'pages', 'stage', *FIELDS])
        output.writeheader()
        summary_output.writeheader()
        for mode in args.modes:
            for pages in args.pages if mode in PDF_MODES else [0]:
                print(f'{mode} {pages} pages', flush=True)
                runs = []
                for iteration in range(1, args.repeat + 1):
                    records = run(mode, pages, iteration, directory)
                    runs.append(records)
                    output.writerows(records)
                    raw.flush()
                for group in zip(*runs, strict=True):
                    if len({r['stage'] for r in group}) != 1:
                        raise RuntimeError('Phase mismatch')
                    stage = group[0]['stage']
                    fields = {k: median(r[k] for r in group) if all(r[k] is not None for r in group)
                              else None for k in FIELDS}
                    summary_output.writerow(dict(mode=mode, pages=pages, stage=stage, **fields))
                    print(f"{stage:20} WS {fields['private_ws']/1e6:7.3f} MB  "
                          f"delta {fields['delta_private_ws']/1e6:+7.3f} MB  "
                          f"heap {fields['delta_heap']:+10} B  peak+ {fields['extra_heap_peak']:10} B")
                summary.flush()


if __name__ == '__main__':
    main()

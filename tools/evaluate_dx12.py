"""Compare DX12 variants on Windows with the same native scroll and zoom workload."""
import argparse
import csv
import os
from statistics import mean, median
from types import SimpleNamespace

from benchmark import TARGET, percentile, run
from sample import make_pdf

VARIANTS = ('baseline', 'small', 'reuse')
EXE = TARGET / 'release/examples/dx12_eval.exe'
RESOURCES = ('textures', 'texture_bytes', 'buffer_bytes', 'peak_texture_bytes',
             'peak_buffer_bytes', 'created', 'rewritten')


def collect(label, iteration, variant, pages):
    folder = TARGET / 'benchmarks'
    name = f'{label}-dx12-{iteration}'
    with (folder / (name + '-memory.csv')).open() as f:
        samples = list(csv.DictReader(f))
    with (folder / (name + '.csv')).open(encoding='utf-8') as f:
        records = list(csv.reader(f))
    if ['variant', variant, '2048' if variant == 'small' else '8192'] not in records:
        raise RuntimeError('Wrong experiment configuration')
    gpu = next(r[2] for r in records if r[:2] == ['gpu', 'Dx12'])
    view = next(r[3:] for r in records if r[:2] == ['phase', 'idle'])
    resources = {r[1]: dict(zip(RESOURCES, map(int, r[2:]), strict=True))
                 for r in records if r[0] == 'resources'}
    if not resources['idle']['texture_bytes'] or 'closed' not in resources:
        raise RuntimeError('Missing wgpu counters or final checkpoint')
    if pages and ('tiled_scroll' not in resources or not resources['closed']['created']):
        raise RuntimeError('No document rendered')
    for phase, counts in resources.items():
        subset = [s for s in samples if s['phase'] == phase]
        ws = [int(s['private_ws']) for s in subset]
        # The final sample can be taken during process teardown. Measure
        # late retention in the second before exit, excluding its last 250 ms.
        late = [int(s['private_ws']) for s in subset
                if .25 <= float(subset[-1]['elapsed_s']) - float(s['elapsed_s']) < 1.25]
        if not ws or not max(ws) or (phase == 'closed' and not late):
            raise RuntimeError(f'No valid private working set for {phase}')
        ms = [float(r[2]) for r in records if r[:2] == ['frame', phase]]
        coverage = next((r[2:] for r in records if r[:2] == ['coverage', phase]), ['', ''])
        yield dict(variant=variant, run=iteration, pages=pages, gpu=gpu, phase=phase,
                   viewport='x'.join(view[:2]), dpi=view[2],
                   median_ws=median(ws), peak_ws=max(ws), late_ws=median(late) if late else '',
                   run_peak_ws=max(int(s['private_ws']) for s in samples),
                   total_peak_ws=max(int(s['peak_total_ws']) for s in samples),
                   frames=len(ms), fps=round(1000 / mean(ms), 3) if ms else '',
                   frame_ms=round(sum(ms), 4), over_budget=sum(t > 1000 / 60 for t in ms),
                   p95_ms=percentile(ms, .95) if ms else '',
                   p99_ms=percentile(ms, .99) if ms else '',
                   max_ms=max(ms) if ms else '', over_20_ms=sum(t > 20 for t in ms),
                   missing=coverage[0], preview=coverage[1], **counts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--repeat', type=int, default=3)
    parser.add_argument('--pages', type=int, default=100, help='0 for the empty viewer')
    parser.add_argument('--variants', nargs='+', choices=VARIANTS, default=VARIANTS)
    parser.add_argument('--summarize', action='store_true', help='Reprocess existing raw logs')
    args = parser.parse_args()
    if args.repeat < 1 or (args.pages and not 10 <= args.pages <= 100):
        parser.error('Use a positive repeat count and 0 or 10–100 pages')
    directory = TARGET / 'benchmarks'
    directory.mkdir(parents=True, exist_ok=True)
    pdf = None
    if args.pages and not args.summarize:
        pdf = directory / f'dx12-{args.pages}.pdf'
        pdf.write_bytes(make_pdf(args.pages))
    with (directory / f'dx12-{args.pages}.csv').open('w', newline='') as f:
        output = None
        for n in range(args.repeat):
            start = n % len(args.variants)
            for variant in args.variants[start:] + args.variants[:start]:
                label = f'eval-{args.pages}-{variant}'
                if not args.summarize:
                    os.environ['PDFAST_DX12_TEST'] = variant
                    run(SimpleNamespace(exe=EXE, label=label, pdf=pdf, desktop=False), 'dx12', n + 1)
                rows = list(collect(label, n + 1, variant, args.pages))
                if output is None:
                    output = csv.DictWriter(f, fieldnames=rows[0])
                    output.writeheader()
                output.writerows(rows)
                f.flush()


if __name__ == '__main__':
    main()

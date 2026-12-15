"""Validate and summarize the multi-tab and print traces for each release."""
import argparse
import csv
from statistics import mean, median
from benchmark import TARGET, percentile

FOLDER = TARGET / 'benchmarks'
MOVES = ('scroll', 'zoom', 'tiled_scroll')


def report(name):
    stem = name + '-default-1'
    with (FOLDER / (stem + '.csv')).open(encoding='utf8') as f:
        log = list(csv.reader(f))
    with (FOLDER / (stem + '-memory.csv')).open() as f:
        samples = list(csv.DictReader(f))

    def events(key):
        return [r for r in log if r[0] == key]

    def motion(key):
        return [float(r[2]) for r in events(key) if r[1] in MOVES]

    def ram(phase):
        return [int(r['private_ws']) for r in samples if r['phase'] == phase]

    old = name.startswith('old8-')
    gpu = 'budget' in name
    switches = len(events('switch'))
    frames = motion('frame')
    work = motion('work')
    assert ['done'] in log and ['desktop', 'true'] in log
    assert events('gpu')[0][1] == 'Dx12'
    assert len(frames) == 900 and len(work) == (900 if gpu else 0)
    assert len(events('worker')) == (8 if old else switches + 1)
    assert all(int(r['worker_private_ws']) > 0 for r in samples if r['phase'] in MOVES)
    assert len(events('raster')) == 1
    raster = events('raster')[0]
    assert raster[1:4] == ['true', '8', '7488000']
    if gpu:
        hits = '2000' if name.endswith('text') else '0'
        assert ['find', 'idle', hits, 'true'] in log
    if not old:
        assert gpu or ['input_hz', '60'] in log
        assert all(int(r['live_workers']) == 1 for r in samples if r['phase'] in MOVES)
        expected_calls = '8' if name.startswith('p22-') and name.endswith('text') else '2'
        assert events('print_work')[0][1] == expected_calls
        assert float(next(r for r in events('result') if r[1] == 'zoom')[5]) > 1.5
    if name.endswith('-switch'):
        assert switches == 80
        assert [int(r[2]) for r in events('switch')] == [(i + 7) % 8 for i in range(80)]
    peak = max(samples, key=lambda r: int(r['private_ws']))
    changing = ram('switch')
    quarter = len(changing) // 4
    coverage = [r for r in events('coverage') if r[1] in MOVES]
    assert len(coverage) == 3
    return dict(trace=name, workers_started=len(events('worker')), switches=switches,
                max_live_workers='' if old else max(int(r['live_workers']) for r in samples),
                switch_peak=max(changing, default=''),
                switch_first_quarter=median(changing[:quarter]) if quarter else '',
                switch_last_quarter=median(changing[-quarter:]) if quarter else '',
                idle_private=median(ram('idle')), peak_private=peak['private_ws'],
                peak_phase=peak['phase'], viewer_at_peak=peak['viewer_private_ws'],
                workers_at_peak=peak['worker_private_ws'],
                peak_total=max(int(r['total_ws']) for r in samples),
                print_phase_peak=max(ram('pause')), print_ms=raster[4],
                render_calls=8 if old else int(events('print_work')[0][1]),
                decode_wait_ms='' if old else events('print_work')[0][2],
                render_ipc_ms='' if old else events('print_work')[0][3],
                convert_ms='' if old else events('print_work')[0][4],
                fps=round(1000 / mean(frames), 3), p99_ms=percentile(frames, .99),
                over_20_ms=sum(t > 20 for t in frames),
                missing='' if old else sum(int(r[2]) for r in coverage),
                previews='' if old else sum(int(r[3]) for r in coverage),
                work_p99_ms=percentile(work, .99) if work else '',
                work_max_ms=max(work, default=''),
                work_over_16_67=sum(t > 1000/60 for t in work) if work else '')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--version', choices=('021', '022'), default='021')
    parser.add_argument('--repeat-text', action='store_true', help='Include the second native text run')
    args = parser.parse_args()
    version = args.version
    names = ['old8-text', 'old8-scan'] if version == '021' else []
    names.extend(f'p{version[1:]}-{suffix}' for suffix in
                 ('text', 'scan', 'switch', 'budget-text', 'budget-scan'))
    if args.repeat_text:
        names.append(f'p{version[1:]}-repeat-text')
    rows = [report(name) for name in names]
    with (FOLDER / f'tabs-{version}.csv').open('w', newline='') as output:
        writer = csv.DictWriter(output, fieldnames=rows[0])
        writer.writeheader()
        writer.writerows(rows)

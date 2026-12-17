"""Repeatable Windows daily-use checks. Pillow and ReportLab generate scan fixtures."""
import argparse
import csv
import os
import subprocess
import threading
import time
from statistics import median
from benchmark import TARGET, monitor
from sample import make_pdf

FOLDER = TARGET / 'daily'
EXE = TARGET / 'release/examples/daily_use.exe'


def fixtures():
    from PIL import Image, ImageDraw, ImageFont
    from reportlab.pdfgen.canvas import Canvas
    from io import BytesIO
    from reportlab.lib.utils import ImageReader

    FOLDER.mkdir(parents=True, exist_ok=True)
    (FOLDER / 'text.pdf').write_bytes(make_pdf(100))
    (FOLDER / 'invalid.pdf').write_bytes(b'This is not a PDF')
    for i in range(5):
        (FOLDER / f'tab-{i}.pdf').write_bytes(make_pdf(100))
    # Each page is a standalone 3-megapixel JPEG, stored once in a PDF XObject.
    pdf = Canvas(str(FOLDER / 'scan.pdf'), pagesize=(600, 780), invariant=1)
    try:
        font = ImageFont.truetype('C:/Windows/Fonts/arial.ttf', 25)
    except OSError:
        # Keep the Windows fixture unchanged. On Linux use Pillow's bundled
        # fallback so crop/pixel regression tests also run headlessly.
        font = ImageFont.load_default(size=25)
    for page in range(1, 13):
        image = Image.new('RGB', (1500, 1950), 'white')
        draw = ImageDraw.Draw(image)
        draw.rectangle((0, 0, 1500, 190), fill='#183352')
        draw.text((95, 75), f'INVOICE   /   2026-12-{page:02}', fill='white', font=font)
        for row in range(43):
            y = 250 + 36 * row
            if row % 2 == 0:
                draw.rectangle((80, y, 1420, y + 35), fill='#eff2f5')
            for x, value in zip((95, 320, 960, 1190),
                                (f'{page}-{row:02}', 'Monthly account statement',
                                 f'{page * row + 1} units', f'{(row+3)*page*390:,}.00')):
                draw.text((x, y + 2), value, font=font, fill='#202020')
        jpeg = BytesIO()
        image.save(jpeg, 'JPEG', quality=85)
        jpeg.seek(0)
        pdf.drawImage(ImageReader(jpeg), 0, 0, width=600, height=780)
        pdf.showPage()
    pdf.save()


def session(i, first):
    env = dict(os.environ, WGPU_BACKEND='dx12', PDFAST_PROFILE_WORKERS='1')
    samples, phase, events = [], ['starting'], []
    start = time.perf_counter()
    with subprocess.Popen([EXE, FOLDER / f'{first}.pdf'], env=env, text=True,
                          stdout=subprocess.PIPE) as proc:
        sampler = threading.Thread(target=monitor, args=(proc, samples, phase))
        sampler.start()
        done = False
        for line in proc.stdout:
            parts = line.strip().split(',')
            if parts[0] == 'phase':
                phase[0] = parts[2]
            elif parts[0] == 'worker':
                phase.append(int(parts[1]))
            elif parts[0] == 'settled':
                elapsed = (time.perf_counter() - start) * 1000
                events.append((*parts[1:], elapsed))
            elif parts[0] == 'done':
                done = True
        sampler.join()
        if proc.wait() or not done or len(events) != 31:
            raise RuntimeError(f'Incomplete test for {first}, run {i}, last event {events[-1:]}')
    with (FOLDER / f'{first}-{i}-memory.csv').open('w', newline='') as f:
        writer = csv.writer(f)
        writer.writerow(['step', 'seconds', 'private_ws', 'total_ws', 'commit', 'peak_total','viewer_private_ws','worker_private_ws','live_workers'])
        writer.writerows(samples)
    for stage, step, tabs, tiles, elapsed in events:
        selected = [r[2] for r in samples if r[0] == step and r[2]]
        # Ignore the final sample(s) as the native window is being destroyed.
        if step == '30':
            selected = [r[2] for r in samples if r[0] == step and r[2] and r[1]*1000 < elapsed-35]
        if not selected:
            raise RuntimeError(f'No memory data at {stage} {step}')
        yield dict(document=first, run=i, step=step, stage=stage, tabs=tabs, tiles=tiles,
                   elapsed_ms=round(elapsed, 2), private_ws=median(selected[-4:]),
                   peak_ws=max(selected), session_peak=max(s[2] for s in samples))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--fixtures-only', action='store_true')
    parser.add_argument('--repeat', type=int, default=3)
    args = parser.parse_args()
    fixtures()
    if args.repeat < 1:
        parser.error('--repeat must be positive')
    if args.fixtures_only:
        return
    with (FOLDER / 'sessions.csv').open('w', newline='') as f:
        writer = None
        for i in range(1, args.repeat + 1):
            for first in (('text', 'scan') if i % 2 else ('scan', 'text')):
                rows = list(session(i, first))
                if writer is None:
                    writer = csv.DictWriter(f, fieldnames=rows[0])
                    writer.writeheader()
                writer.writerows(rows)
                f.flush()
                print(first, i, rows[0], rows[19], rows[30], flush=True)


if __name__ == '__main__':
    main()

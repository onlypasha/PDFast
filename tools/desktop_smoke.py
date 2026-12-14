"""Exercise launch forwarding with two actual PDFast processes and synthetic PDFs."""
import os
from pathlib import Path
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
EXE = ROOT / 'target' / 'release' / 'pdfast.exe'
FILES = ROOT / 'target' / 'daily'


def wait_for(predicate, timeout):
    until = time.monotonic() + timeout
    while not predicate():
        if time.monotonic() > until:
            raise TimeoutError('PDFast did not reach the expected state')
        time.sleep(.05)


def main():
    with tempfile.TemporaryDirectory(prefix='pdfast-test-') as tmp:
        profile = Path(tmp)
        history = profile / 'history.tsv'
        env = dict(os.environ, PDFAST_PROFILE_DIR=tmp, PDFAST_BENCH_DESKTOP=tmp,
                   PDFAST_BENCH_PACED='1')
        env.pop('PDFAST_BENCH_SWITCHES', None)
        env.pop('PDFAST_BENCH_FIND', None)
        env.pop('PDFAST_BENCH_PRINT', None)
        # The first process uses the real viewer with a finite input trace.
        # The second uses normal command-line handling with relative paths.
        with subprocess.Popen([EXE, '--benchmark', 'text.pdf'], env=env, cwd=FILES,
                              stdout=subprocess.DEVNULL) as owner:
            wait_for(history.exists, 12)
            assert str(FILES / 'text.pdf') in history.read_text(encoding='utf8')
            start = time.monotonic()
            subprocess.run([EXE, 'invalid.pdf', 'tab-0.pdf', 'tab-1.pdf', 'tab-0.pdf'],
                           env=env, cwd=FILES, timeout=7, check=True)
            elapsed = time.monotonic() - start
            assert owner.poll() is None
            assert (profile / 'pid').read_text() == str(owner.pid)
            wait_for(lambda: 'tab-0.pdf' in history.read_text(encoding='utf8'), 8)
            # Only documents actually visited should enter the reading history.
            assert 'tab-1.pdf' not in history.read_text(encoding='utf8')
            subprocess.run([EXE, 'tab-1.pdf'], env=env, cwd=FILES, timeout=7, check=True)
            wait_for(lambda: 'tab-1.pdf' in history.read_text(encoding='utf8'), 8)
            records = history.read_text(encoding='utf8').splitlines()[1:]
            assert len(records) == 3, records
            assert {row.split('\t')[-1] for row in records} == {
                str(FILES / name) for name in ['text.pdf', 'tab-0.pdf', 'tab-1.pdf']}
            assert not list((profile / 'inbox').glob('*.open'))
            print(f'Forwarded in {elapsed * 1000:.0f} ms. Three distinct valid files, no failed opens in history.')
            assert owner.wait(timeout=75) == 0


if __name__ == '__main__':
    main()

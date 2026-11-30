#!/usr/bin/env python3
"""The a64 assembler layer's tests (honkc/be/a64/test.honk), then a second
oracle for its encoders: every single-word encoding the tests list
(`<hex word> <assembly>` lines) is assembled by llvm-mc, and each word
must be the one honk's encoder produced. Without llvm-mc the runner fails:
it cannot judge what it names.

  honkc/be/testdata/a64/run.py --honkc <honkc> --out <new dir>
"""
import argparse
from pathlib import Path
import re
import shutil
import subprocess


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--honkc', type=Path, required=True)
    ap.add_argument('--out', type=Path, required=True)
    a = ap.parse_args()
    root = Path(__file__).resolve().parents[4]
    out = a.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    mc = shutil.which('llvm-mc-20') or shutil.which('llvm-mc')
    if mc is None:
        print('FAIL no llvm-mc-20 or llvm-mc: the encodings cannot be checked')
        return 1
    listing = out / 'listing'
    p = subprocess.run([str(a.honkc.resolve()), 'run', '--stdlib', str(root / 'stdlib'),
                        'honkc/be/a64/test.honk', '--', str(listing)],
                       cwd=root, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=1200)
    (out / 'test.stdout').write_text(p.stdout)
    (out / 'test.stderr').write_text(p.stderr)
    summary = re.findall(r'^a64: (\d+) checks, (\d+) failed$', p.stdout, re.M)
    print(p.stdout.strip())
    if p.returncode != 0 or len(summary) != 1 or summary[0][1] != '0' or int(summary[0][0]) == 0:
        print(f'FAIL test.honk: exit {p.returncode}, summary {summary}')
        print(p.stderr[-2000:])
        return 1
    lines = [l.split(' ', 1) for l in listing.read_text().splitlines()] if listing.exists() else []
    if not lines or any(len(l) != 2 for l in lines):
        print(f'FAIL the test wrote no listing, or a line without its assembly ({len(lines)} lines)')
        return 1
    (out / 'asm.s').write_text(''.join(asm + '\n' for _, asm in lines))
    q = subprocess.run([mc, '-triple=aarch64', '-mattr=+fp-armv8', '-show-encoding', str(out / 'asm.s')],
                       capture_output=True, text=True, timeout=600)
    (out / 'mc.out').write_text(q.stdout + q.stderr)
    words = ['%02x%02x%02x%02x' % tuple(int(b, 16) for b in reversed(m))
             for m in re.findall(r'encoding: \[0x(..),0x(..),0x(..),0x(..)\]', q.stdout)]
    if q.returncode != 0 or len(words) != len(lines):
        print(f'FAIL llvm-mc exit {q.returncode}: {len(words)} encodings for {len(lines)} lines')
        print(q.stderr[-2000:])
        return 1
    bad = [(ours, theirs, asm) for (ours, asm), theirs in zip(lines, words) if ours.lower() != theirs]
    for ours, theirs, asm in bad:
        print(f'MISMATCH {ours} {theirs} {asm}')
    print(f'llvm_check: {len(lines)} encodings, {len(bad)} differ from llvm-mc')
    return int(bool(bad))


if __name__ == '__main__':
    raise SystemExit(main())

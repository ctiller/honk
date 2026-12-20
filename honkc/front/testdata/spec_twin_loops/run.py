#!/usr/bin/env python3
"""A spec function with assignments, loops, `break` and `continue`, called by
a claim checked at run time (proofs §4.6): honkc compiles it to run, as
honki runs it. Each program's first line is `// expect: <stdout>`; it runs
at each backend and level."""
from pathlib import Path
import argparse
import subprocess

p = argparse.ArgumentParser(description=__doc__)
p.add_argument('--honkc', type=Path, required=True)
p.add_argument('--out', type=Path, required=True)
a = p.parse_args()
a.out.mkdir(parents=True, exist_ok=False)
here = Path(__file__).resolve().parent
root = here.parents[3]
wrong = []
runs = 0
for src in sorted(here.glob('*.honk')):
    want = src.read_text().splitlines()[0].removeprefix('// expect: ') + '\n'
    for backend in ('ir', 'x64', 'c'):
        for level in ('-O0', '-O1', '-O2'):
            name = f'{src.stem}.{backend}{level}'
            q = subprocess.run([str(a.honkc), 'run', '--trust=unverified', '--backend', backend, level, str(src)],
                               cwd=root, capture_output=True, text=True, timeout=600)
            (a.out / (name + '.stdout')).write_text(q.stdout)
            (a.out / (name + '.stderr')).write_text(q.stderr)
            runs += 1
            if q.returncode != 0 or q.stdout != want:
                wrong.append(f'{name}: rc {q.returncode}, {q.stdout!r}, not {want!r}; {q.stderr[-300:]!r}')
assert not wrong, '\n'.join(wrong)
print(f'spec_twin_loops: {runs} runs as honki runs them')

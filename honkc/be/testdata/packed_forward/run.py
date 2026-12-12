"""Exact vector forwarding: component proofs and native before/after outcomes."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

p = argparse.ArgumentParser()
p.add_argument('--compiler', type=Path, required=True)
p.add_argument('--out', type=Path, required=True)
a = p.parse_args()
a.out.mkdir(parents=True, exist_ok=False)
fixtures = Path(__file__).resolve().parent
root = fixtures.parents[3]
env = {k: v for k, v in os.environ.items()
       if not k.startswith('HONKC_') and k != 'HONK_STDLIB'}
paths = sorted(fixtures.glob('*.clif'))
args = []
for path in paths:
    text = path.read_text()
    want = re.search(r'^; run: %f\(\) == (\S+)$', text, re.M).group(1)
    kind = re.search(r'^; forward: (\S+)$', text, re.M).group(1)
    args.extend([path, want, kind])


def run(name, cmd):
    cmd = list(map(str, cmd))
    (a.out / (name + '.command.json')).write_text(json.dumps(cmd) + '\n')
    q = subprocess.run(cmd, cwd=root, env=env, capture_output=True, text=True)
    (a.out / (name + '.stdout')).write_text(q.stdout)
    (a.out / (name + '.stderr')).write_text(q.stderr)
    assert q.returncode == 0, (name, q.returncode, q.stdout, q.stderr)
    return q.stdout, q.stderr


out, err = run('component', [a.compiler, 'run', 'honkc/be/opt/sfwd_test.honk', '--', *args])
assert f'{len(paths)} cases, 0 failures' in out, (out, err)
optimized = a.out / 'optimized'
optimized.mkdir()
# optimize.honk built once, then run per fixture (as `honkc run` would).
run('build-optimize', [a.compiler, 'build', '--trust=unverified', '-O0', fixtures.parent / 'packed_span/optimize.honk', '-o', a.out / 'optimize'])
for path in paths:
    out, err = run('optimize-' + path.stem, [a.out / 'optimize', path])
    comments = '\n'.join(x for x in path.read_text().splitlines() if x.startswith(';'))
    (optimized / path.name).write_text(comments + '\n' + out)
for name, directory in [('native', fixtures), ('optimized-native', optimized)]:
    out, err = run(name, [a.compiler, 'run', 'honkc/be/x64/isel_test.honk', '--', directory])
    assert f'{len(paths)} runs (0 interpreter-only), {4 * len(paths)} native outcomes compared, 0 modules failed' in out, (out, err)
result = dict(status='PASS', component_cases=len(paths), native_outcomes=4 * len(paths),
              fixture_hashes={p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in paths})
(a.out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
print(json.dumps(result))

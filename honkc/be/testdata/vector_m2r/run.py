"""Vector memory promotion, forged witnesses, and native stack initialization."""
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
runs = sum(len(re.findall(r'^; run:', p.read_text(), re.M)) for p in paths)


def run(name, cmd):
    cmd = list(map(str, cmd))
    (a.out / (name + '.command.json')).write_text(json.dumps(cmd) + '\n')
    q = subprocess.run(cmd, cwd=root, env=env, capture_output=True, text=True)
    (a.out / (name + '.stdout')).write_text(q.stdout)
    (a.out / (name + '.stderr')).write_text(q.stderr)
    assert q.returncode == 0, (name, q.returncode, q.stdout, q.stderr)
    return q.stdout


phi = sorted(fixtures.glob('phi_*.clif'))
out = run('proofs', [a.compiler, 'run', 'honkc/be/opt/vector_m2r_test.honk', '--', *phi])
checks = 1 + 7 * len(phi)
assert f'{checks} checks, 0 failures' in out, out
optimized = a.out / 'optimized'
optimized.mkdir()
# optimize.honk built once, then run per fixture (as `honkc run` would).
run('build-optimize', [a.compiler, 'build', '--trust=unverified', '-O0', fixtures.parent / 'packed_span/optimize.honk', '-o', a.out / 'optimize'])
for path in paths:
    out = run('optimize-' + path.stem, [a.out / 'optimize', path])
    assert 'function %' in out, (path, out)
    comments = '\n'.join(x for x in path.read_text().splitlines() if x.startswith(';'))
    (optimized / path.name).write_text(comments + '\n' + out)
for name, directory in [('before', fixtures), ('after', optimized)]:
    out = run('native-' + name,
              [a.compiler, 'run', 'honkc/be/x64/isel_test.honk', '--', directory])
    assert f'{runs} runs (0 interpreter-only), {4*runs} native outcomes compared, 0 modules failed' in out, out
result = dict(status='PASS', proof_checks=checks, fixtures=len(paths),
              native_outcomes=4*runs,
              fixture_hashes={p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in paths})
(a.out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
print(json.dumps(result))

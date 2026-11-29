"""Bit-exact lane projections, corrupted proofs, and every native allocator."""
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
p.add_argument('--component-only', action='store_true')
a = p.parse_args()
a.out.mkdir(parents=True, exist_ok=False)
fixtures = Path(__file__).resolve().parent
root = fixtures.parents[3]
env = {k: v for k, v in os.environ.items()
       if not k.startswith('HONKC_') and k != 'HONK_STDLIB'}
paths = sorted(fixtures.glob('*.clif'))
args = []
checks = 0
for path in paths:
    text = path.read_text()
    want = re.search(r'^; run: %f\(\) == (\S+)$', text, re.M).group(1)
    kind = re.search(r'^; forward: (\S+)$', text, re.M).group(1)
    checks += 15 if kind == 'positive' else 2
    args.extend([path, want, kind])


def run(name, cmd):
    cmd = list(map(str, cmd))
    (a.out / (name + '.command.json')).write_text(json.dumps(cmd) + '\n')
    q = subprocess.run(cmd, cwd=root, env=env, capture_output=True, text=True)
    (a.out / (name + '.stdout')).write_text(q.stdout)
    (a.out / (name + '.stderr')).write_text(q.stderr)
    assert q.returncode == 0, (name, q.returncode, q.stdout, q.stderr)
    return q.stdout


out = run('component', [a.compiler, 'run', 'honkc/be/opt/lane_forward_test.honk', '--', *args])
assert f'{checks} checks, 0 failures' in out, out
out = run('invalid', [a.compiler, 'run', fixtures / 'verify.honk', '--',
                      *sorted((fixtures / 'invalid').glob('*.clif'))])
assert '6 rejection cases, 0 failures' in out, out
if not a.component_only:
    optimized = a.out / 'optimized'
    optimized.mkdir()
    all_paths = paths + sorted((fixtures / 'direct').glob('*.clif'))
    batch = []
    for path in all_paths:
        batch.extend([path, optimized / (path.parent.name + '-' + path.name)])
    run('optimize-batch', [a.compiler, 'run', fixtures / 'optimize.honk', '--', *batch])
    for path in all_paths:
        target = optimized / (path.parent.name + '-' + path.name)
        out = target.read_text()
        comments = '\n'.join(x for x in path.read_text().splitlines() if x.startswith(';'))
        if '; forward: positive' in comments:
            assert not re.search(r'\bload\.f(?:32|64)\s', out), (path, out)
        target.write_text(comments + '\n' + out)
    for name, directory, count in [('native', fixtures, len(paths)),
                                   ('direct', fixtures / 'direct', 8),
                                   ('optimized', optimized, len(paths) + 8)]:
        out = run(name, [a.compiler, 'run', 'honkc/be/x64/isel_test.honk', '--', directory])
        assert f'{count} runs (0 interpreter-only), {3 * count} native outcomes compared, 0 modules failed' in out, out
result = dict(status='PASS', proof_checks=checks, component_only=a.component_only,
              fixture_hashes={str(p.relative_to(fixtures)): hashlib.sha256(p.read_bytes()).hexdigest()
                              for p in sorted(fixtures.rglob('*.clif'))})
(a.out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
print(json.dumps(result))

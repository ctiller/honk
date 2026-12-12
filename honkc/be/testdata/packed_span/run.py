import argparse
import hashlib
import json
import os
from pathlib import Path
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


def run(name, cmd, expected=0):
    cmd = list(map(str, cmd))
    (a.out / (name + '.command.json')).write_text(json.dumps(cmd) + '\n')
    q = subprocess.run(cmd, cwd=root, env=env, capture_output=True, text=True)
    (a.out / (name + '.stdout')).write_text(q.stdout)
    (a.out / (name + '.stderr')).write_text(q.stderr)
    assert q.returncode == expected, (name, q.returncode, q.stdout, q.stderr)
    return q.stdout, q.stderr


def native(name, directory):
    out, err = run(name, [a.compiler, 'run', 'honkc/be/x64/isel_test.honk', '--', directory])
    assert '328 runs (0 interpreter-only), 1312 native outcomes compared, 0 modules failed' in out, (out, err)
    for allocator in ['ra', 'spill']:
        obj = root / 'build/be_x64_isel' / ('span_' + allocator + '.o')
        saved = a.out / (name + '-' + allocator + '.o')
        saved.write_bytes(obj.read_bytes())
        exe = a.out / (name + '-' + allocator)
        run(name + '-' + allocator + '-cc',
            ['cc', '-std=c99', '-pedantic', '-Wall', '-Wextra', '-Werror', '-O1',
             fixtures / 'guard.c', saved, '-o', exe])
        out, err = run(name + '-' + allocator + '-guard', [exe])
        assert out == 'PASS 32 guarded loads/stores with exact byte extents\n', (out, err)


native('native', fixtures)
out, err = run('invalid', [a.compiler, 'run', 'honkc/be/x64/isel_test.honk', '--', fixtures / 'invalid'], 1)
assert err.count('rejected:') == 4 and '4 modules failed' in out, (out, err)
for name in ['signed', 'narrow', 'integer', 'store']:
    assert name + '.clif:\nrejected:' in err, (name, err)
optimized = a.out / 'optimized'
optimized.mkdir()
# optimize.honk built once, then run per fixture (as `honkc run` would).
run('build-optimize', [a.compiler, 'build', '--trust=unverified', '-O0', fixtures / 'optimize.honk', '-o', a.out / 'optimize'])
for path in sorted(fixtures.glob('*.clif')):
    out, err = run('optimize-' + path.stem, [a.out / 'optimize', path])
    comments = '\n'.join(x for x in path.read_text().splitlines() if x.startswith(';'))
    (optimized / path.name).write_text(comments + '\n' + out)
native('optimized-native', optimized)
result = dict(status='PASS', interpreted_cases_per_phase=328,
              native_outcomes=1312, guarded_memory_operations=128,
              rejected_modules=4,
              fixture_hashes={p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                              for p in sorted(fixtures.glob('*.clif'))},
              limitations='Backend memory support only; no semantic aggregate packing.')
(a.out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
print(json.dumps(result))

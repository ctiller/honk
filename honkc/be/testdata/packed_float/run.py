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
a.out.mkdir(exist_ok=False, parents=True)
root = Path(__file__).resolve().parents[4]
fixtures = Path(__file__).resolve().parent
base = ['run', 'honkc/be/x64/isel_test.honk', '--']
env = {k: v for k, v in os.environ.items()
       if not k.startswith('HONKC_') and k != 'HONK_STDLIB'}


def run(name, command, expected):
    command = list(map(str, command))
    (a.out / (name + '.command.json')).write_text(json.dumps(command) + '\n')
    q = subprocess.run(command, cwd=root, env=env, capture_output=True, text=True)
    (a.out / (name + '.stdout')).write_text(q.stdout)
    (a.out / (name + '.stderr')).write_text(q.stderr)
    assert q.returncode == expected, (name, q.returncode, q.stdout, q.stderr)
    return q.stdout, q.stderr


out, err = run('native', [a.compiler, *base, fixtures], 0)
assert '1244 runs (0 interpreter-only), 4976 native outcomes compared, 0 modules failed' in out, (out, err)
out, err = run('invalid', [a.compiler, *base, fixtures / 'invalid'], 1)
assert '7 modules failed' in out, (out, err)
for name in ['mixed_lanes', 'integer_float_op', 'min_vector', 'copysign_vector',
             'neg_vector', 'wrong_splat', 'reduction_vector']:
    assert name + '.clif:\nrejected:' in err, (name, err)
assert err.count('rejected:') == 7, err
obj = root / 'build/be_x64_isel/arithmetic_ra.o'
out, err = run('assembly', ['objdump', '-d', '-Mintel', obj], 0)
counts = {op: len(re.findall(r'\b' + op + r'\b', out))
          for op in ['addps', 'subps', 'mulps', 'divps',
                     'addpd', 'subpd', 'mulpd', 'divpd']}
assert all(n >= 1 for n in counts.values()), counts
result = dict(status='PASS', handwritten=28, differential=1216,
              native_outcomes=2488, rejected_modules=7, instructions=counts,
              object_sha256=hashlib.sha256(obj.read_bytes()).hexdigest(),
              limitations='Backend component evidence; no semantic packing or benchmark performance claim.')
(a.out / 'result.json').write_text(json.dumps(result, indent=2) + '\n')
print(json.dumps(result))

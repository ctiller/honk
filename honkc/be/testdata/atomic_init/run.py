"""An atomic load in a global's initializer is a plain load, made there
(init_load.honk) or in a function it calls that main calls too
(init_load_call.honk): for each backend and level, gs_init_globals and what
it calls make no atomic operation, main's own load still is one, and the
output is right."""
from pathlib import Path
import argparse, re, subprocess

p = argparse.ArgumentParser()
p.add_argument('--honkc', type=Path, required=True)
p.add_argument('--out', type=Path, required=True)
a = p.parse_args()
a.out.mkdir(parents=True, exist_ok=False)
here = Path(__file__).resolve().parent
root = here.parents[3]
ATOMIC = ('gs_ir_atomic_load', 'gs_ir_atomic_cas', 'gs_atomic_written')


def functions(dump):
    """Each function's lines in a dump, by name."""
    fs, cur = {}, None
    for l in dump.splitlines():
        m = re.match(r'function %(.+?)\((?:\w|, )*\)(?: -> [^{!]*)?(?: !.*)?\s*\{$', l)
        if m:
            cur = fs.setdefault(m.group(1), [])
        elif l == '}':
            cur = None
        elif cur is not None:
            cur.append(l.strip())
    return fs


def atomics(fs, f, seen=None):
    """The atomic operations function f makes, its calls' included, each
    function counted once (a recursive one calls itself)."""
    seen = set() if seen is None else seen
    seen.add(f)
    out = []
    for l in fs.get(f, []):
        m = re.search(r'(?:^|= )call %([^(]+)\(', l)
        if m and m.group(1) in ATOMIC:
            out.append(m.group(1))
        elif m and m.group(1) in fs and m.group(1) not in seen:
            out += atomics(fs, m.group(1), seen)
    return out


wrong = []
for src, backend, level in [(here / f, b, l) for f in ('init_load.honk', 'init_load_call.honk')
                            for b in ('ir', 'x64') for l in ('-O0', '-O1', '-O2')]:
    name = src.stem + '.' + backend + level
    q = subprocess.run([str(x) for x in (a.honkc, 'run', '--trust=unverified', '--backend', backend, level,
                                         '--opt-dump', src)], cwd=root, capture_output=True, text=True)
    (a.out / (name + '.stdout')).write_text(q.stdout)
    (a.out / (name + '.stderr')).write_text(q.stderr)
    assert q.returncode == 0, (name, q.returncode, q.stdout[-2000:], q.stderr[-2000:])
    fs = functions(q.stderr if 'function %' in q.stderr else q.stdout)
    assert 'gs_init_globals' in fs, (name, sorted(fs))
    main = [f for f in fs if re.fullmatch(r's\d+_main', f)]
    assert len(main) == 1, (name, sorted(fs))
    if atomics(fs, 'gs_init_globals'):
        wrong.append(f'{name}: the initializer makes {atomics(fs, "gs_init_globals")}')
    if atomics(fs, main[0]) != ['gs_ir_atomic_load']:
        wrong.append(f'{name}: main makes {atomics(fs, main[0])}, not one load')
    if not q.stdout.endswith('5 5\n'):
        wrong.append(f'{name}: the output is {q.stdout[-600:]!r}')
assert not wrong, '\n'.join(wrong)
print('atomic_init: no atomic operation in the initializers in 2 programs at 2 backends x 3 levels')

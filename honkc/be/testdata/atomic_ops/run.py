"""be/opt keeps every atomic operation (ops.honk): for each backend and
level, the operations and prints of the optimized IR, in layout order from
main, are the program's; no plain load or store reaches an atomic global;
x64's machine code calls what its IR calls (which needs objdump); and the
output is right."""
from pathlib import Path
import argparse, collections, re, shutil, subprocess

p = argparse.ArgumentParser()
p.add_argument('--honkc', type=Path, required=True)
p.add_argument('--out', type=Path, required=True)
a = p.parse_args()
a.out.mkdir(parents=True, exist_ok=False)
assert shutil.which('objdump'), 'objdump is missing: the machine code cannot be checked'
here = Path(__file__).resolve().parent
root = here.parents[3]
src = here / 'ops.honk'

WRITE = 'W L C '
WANT = (WRITE                      # main's n.add(1)
        + 'L L L o '               # adjacent
        + 'L L o '                 # unused
        + 'o L o '                 # loop_load
        + WRITE * 2 + 'o '         # two_stores
        + WRITE + 'L o '           # store_load
        + (WRITE + 'L ') * 2 + 'o '  # two_atomics
        + 'L o '                   # narrowed
        + 'L L L L o o L o '       # widths
        + WRITE * 6 + 'o '         # writes
        + 'L L o').split()         # peeks
OPS = {'gs_ir_atomic_load': 'L', 'gs_ir_atomic_cas': 'C', 'gs_atomic_written': 'W', 'gs_out_bytes': 'o'}
ATOMICS = ('n', 'm', 'wide', 'small', 'half', 'word', 'flag')
OUTPUT = """adjacent 111
unused
turn
turn
loop 4
two stores
store load 7
two atomics 0 1
narrowed 17 34 26197
widths -1 65535 -7 false
taken
then 1
writes -1 65535 -7 -8 true 9 false false
peeks 2
"""


def run(name, *argv):
    q = subprocess.run([str(x) for x in argv], cwd=root, capture_output=True, text=True)
    (a.out / (name + '.stdout')).write_text(q.stdout)
    (a.out / (name + '.stderr')).write_text(q.stderr)
    assert q.returncode == 0, (name, q.returncode, q.stdout[-2000:], q.stderr[-2000:])
    return q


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


def ops(fs, f, depth=0):
    """The operations and prints of function f in layout order, its calls' in place."""
    assert depth < 20, f
    out = []
    for l in fs[f]:
        m = re.search(r'(?:^|= )call %([^(]+)\(', l)
        if m and m.group(1) in OPS:
            out.append(OPS[m.group(1)])
        elif m and m.group(1) in fs:
            out += ops(fs, m.group(1), depth + 1)
    return out


def plain(fs):
    """The plain loads and stores whose address is an atomic global's."""
    bad = []
    for f, ls in fs.items():
        if f == 'gs_init_globals' or f == 'gs_main':
            continue   # (its first value, before the program starts)
        at = set()
        for l in ls:
            m = re.match(r'(v\d+) = sym_addr\.i64 %g\d+_(\w+)', l)
            if m and m.group(2) in ATOMICS:
                at.add(m.group(1))
        for l in ls:
            m = re.match(r'(?:v\d+ = \w*load\S* (v\d+)|\w*store\S* v\d+, (v\d+))', l)
            if m and (m.group(1) or m.group(2)) in at:
                bad.append(f'{f}: {l}')
    return bad


wrong = []
for backend in ('ir', 'x64'):
    for level in ('-O0', '-O1', '-O2'):
        name = backend + level
        q = run(name, a.honkc, 'run', '--trust=unverified', '--backend', backend, level, '--opt-dump', src)
        text = q.stderr if 'function %' in q.stderr else q.stdout
        fs = functions(text)
        main = [f for f in fs if re.fullmatch(r's\d+_main', f)]
        assert len(main) == 1, (name, sorted(fs))
        got = ops(fs, main[0])
        if got != WANT:
            wrong.append(f'{name}: the atomic operations are\n    {" ".join(got)}\n  not\n    {" ".join(WANT)}')
        wrong += [f'{name}: a plain access of an atomic, {b}' for b in plain(fs)]
        if not q.stdout.endswith(OUTPUT):
            wrong.append(f'{name}: the output is {q.stdout[-600:]!r}')
        if backend == 'x64':
            exe = a.out / (name + '.exe')
            run(name + '.build', a.honkc, 'build', '--trust=unverified', '--backend', 'x64', level, src, '-o', exe)
            code = run(name + '.objdump', 'objdump', '-d', '--no-show-raw-insn', exe).stdout
            ir = collections.Counter(m for ls in fs.values() for l in ls
                                     for m in re.findall(r'call %(gs_ir_atomic_\w+)\(', l))
            x = collections.Counter(re.findall(r'\scall\s+\S+ <(gs_ir_atomic_\w+)>', code))
            if x != ir:
                wrong.append(f'{name}: the machine code calls {dict(x)}, its IR {dict(ir)}')
assert not wrong, '\n'.join(wrong)
print(f'atomic_ops: {len(WANT)} operations and prints kept at 2 backends x 3 levels')

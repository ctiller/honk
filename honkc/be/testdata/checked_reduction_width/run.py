#!/usr/bin/env python3
"""Check accumulator eligibility, replay the rejected rewrite, and run native IR."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--honkc', type=Path, required=True)
    ap.add_argument('--out', type=Path, required=True)
    a = ap.parse_args()
    root = Path(__file__).resolve().parents[4]
    out = a.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    (out / 'matrix').mkdir()
    compiler = a.honkc.resolve()
    env = {k: v for k, v in os.environ.items()
           if not k.startswith('HONKC_') and k != 'HONK_STDLIB'}
    fixture = Path(__file__).with_name('widths.clif')
    old = Path(__file__).with_name('checked32-original.after.clif')
    helper = root / 'honkc/be/opt/checked_reduction_width_test.honk'
    dump = lambda p, x: p.write_text(json.dumps(x, indent=2) + '\n')
    dump(out / 'inputs.json', dict(compiler=str(compiler), compiler_sha256=sha(compiler),
         runner_sha256=sha(__file__), fixture_sha256=sha(fixture),
         retained_old_ir_sha256=sha(old), helper_sha256=sha(helper)))

    def run(name, command):
        command = list(map(str, command))
        dump(out / (name + '.command.json'), command)
        p = subprocess.run(command, cwd=root, env=env, capture_output=True, text=True, timeout=180)
        (out / (name + '.stdout.log')).write_text(p.stdout)
        (out / (name + '.stderr.log')).write_text(p.stderr)
        assert p.returncode == 0, name + ' failed; outputs retained'
        return p.stdout

    log = run('component', [compiler, 'run', helper, '--', fixture, old, out])
    rows = re.findall(r'^CHECK function=(\w+) facts=(true|false) vectorized=(\d+) checker=(\d+) verify=(\d+) witness=(\d+)$', log, re.M)
    assert len(rows) == 6
    assert {(name, facts) for name, facts, *_ in rows} == {(n, f) for n in ['checked32', 'wrapping32', 'checked64'] for f in ['false', 'true']}
    for name, facts, vectorized, checker, verified, witness in rows:
        expected = '0' if name == 'checked32' else '1'
        assert (vectorized, checker, verified, witness) == (expected, '0', '0', '0' if expected == '0' else '8'), (name, facts)
        text = (out / 'matrix' / f'{name}-{facts}.clif').read_text()
        assert ('load.i32x4' in text) == (name != 'checked32')
        assert text.count('; run: ') == 5
        if name == 'wrapping32':
            assert 'reduce_add.i32' in text
        if name == 'checked64':
            assert 'reduce_add.i64' in text
    replays = re.findall(r'^OLD_REPLAY facts=(true|false) identical=true witness=8 checker=(\d+) verify=2$', log, re.M)
    assert len(replays) == 2 and {x[0] for x in replays} == {'false', 'true'}
    assert all(int(x[1]) > 0 for x in replays)
    for facts in ['false', 'true']:
        assert (out / f'replayed-old-{facts}.clif').read_bytes() == old.read_bytes()
    assert len(re.findall(r'^OUTCOME ', log, re.M)) == 60
    assert '6 producer controls, 60 interpreter outcomes, 2 independent old-rewrite rejections, 0 failed' in log
    native = run('native', [compiler, 'run', 'honkc/be/x64/isel_test.honk', '--', out / 'matrix'])
    assert '6 modules, 30 runs (0 interpreter-only), 120 native outcomes compared, 0 modules failed' in native
    result = dict(status='PASS', producer_controls=6, interpreter_outcomes=60,
                  old_rewrite_rejections=2, native_ir_runs=30, native_outcomes=90,
                  retained_old_ir_sha256=sha(old), rows=rows, replays=replays)
    dump(out / 'result.json', result)
    print(json.dumps(result), flush=True)


if __name__ == '__main__':
    main()

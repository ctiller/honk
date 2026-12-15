#!/usr/bin/env python3
"""Check generate-fuzzers' programs for generators of structs: each case,
copied to a work directory, has its fuzzer generated, built and run, which
must report every sample ok. A source given by a path that is not names
(keywords and primitive types' names excluded) from the output's directory
is an error, not an import that cannot parse; a proof whose inputs cannot
be generated (declined/) is reported, and the rest still builds."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import shutil
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--honkc', type=Path, required=True)
    parser.add_argument('--repo', type=Path)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--timeout', type=float, default=600)
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    repo = args.repo.resolve() if args.repo else here.parents[3]
    compiler = args.honkc.resolve()
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    env = {k: v for k, v in os.environ.items() if not k.startswith('HONKC_')}

    def invoke(command, cwd):
        try:
            r = subprocess.run(command, cwd=cwd, env=env, capture_output=True,
                               text=True, timeout=args.timeout)
            return dict(command=command, status=r.returncode, stdout=r.stdout, stderr=r.stderr)
        except subprocess.TimeoutExpired:
            return dict(command=command, timed_out=True)

    rows = []
    for source in sorted(here.glob('*.honk')):
        with tempfile.TemporaryDirectory() as work:
            stdlib = str(repo / 'stdlib')
            shutil.copy(source, Path(work) / source.name)
            steps = [invoke([str(compiler), 'generate-fuzzers', source.name, '-o', 'fz.honk',
                             '--stdlib', stdlib], work)]
            if steps[-1].get('status') == 0:
                steps.append(invoke([str(compiler), 'build', '--admit', '--trust=unverified', '-O0',
                                     '--stdlib', stdlib, 'fz.honk', '-o', 'fz'], work))
            if steps[-1].get('status') == 0:
                steps.append(invoke(['./fz', 'all', '50', '1'], work))
            ok = len(steps) == 3 and steps[-1].get('status') == 0
        rows.append(dict(file=source.name, steps=steps, ok=ok,
                         source_sha256=hashlib.sha256(source.read_bytes()).hexdigest()))
        print(source.name, 'PASS' if ok else 'FAIL', flush=True)
    with tempfile.TemporaryDirectory() as work:
        source = sorted(here.glob('*.honk'))[0]
        step = invoke([str(compiler), 'generate-fuzzers', str(source), '-o', 'fz.honk',
                       '--stdlib', str(repo / 'stdlib')], work)
        ok = (step.get('status') == 1 and 'is not a sequence of names' in step.get('stderr', '')
              and not (Path(work) / 'fz.honk').exists())
    rows.append(dict(file='(absolute source path)', steps=[step], ok=ok))
    print('(absolute source path)', 'PASS' if ok else 'FAIL', flush=True)
    # A source path one of whose names is a keyword or a primitive type's
    # name cannot be imported, so it is refused like any other non-name.
    for bad in ('fn', 'i64', 'sub/struct', 'by', 'sub/unwind'):
        with tempfile.TemporaryDirectory() as work:
            dest = Path(work) / (bad + '.honk')
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(sorted(here.glob('*.honk'))[0], dest)
            step = invoke([str(compiler), 'generate-fuzzers', bad + '.honk', '-o', 'fz.honk',
                           '--stdlib', str(repo / 'stdlib')], work)
            ok = (step.get('status') == 1 and 'is not a sequence of names' in step.get('stderr', '')
                  and not (Path(work) / 'fz.honk').exists())
        rows.append(dict(file=f'(source named {bad}.honk)', steps=[step], ok=ok))
        print(f'(source named {bad}.honk)', 'PASS' if ok else 'FAIL', flush=True)
    # Inputs the generator cannot make: each such proof is reported, and
    # the program written for the rest still builds.
    for source in sorted((here / 'declined').glob('*.honk')):
        with tempfile.TemporaryDirectory() as work:
            stdlib = str(repo / 'stdlib')
            shutil.copy(source, Path(work) / source.name)
            steps = [invoke([str(compiler), 'generate-fuzzers', source.name, '-o', 'fz.honk',
                             '--stdlib', stdlib], work)]
            want = source.read_text().count('proof ')
            said = steps[0].get('stderr', '').count('cannot generate inputs for')
            ok = said == want and (Path(work) / 'fz.honk').exists()
            if ok:
                steps.append(invoke([str(compiler), 'build', '--admit', '--trust=unverified', '-O0',
                                     '--stdlib', stdlib, 'fz.honk', '-o', 'fz'], work))
                ok = steps[-1].get('status') == 0
        rows.append(dict(file='declined/' + source.name, steps=steps, ok=ok,
                         source_sha256=hashlib.sha256(source.read_bytes()).hexdigest()))
        print('declined/' + source.name, 'PASS' if ok else 'FAIL', flush=True)
    (output / 'results.json').write_text(json.dumps(dict(
        compiler=str(compiler), compiler_sha256=hashlib.sha256(compiler.read_bytes()).hexdigest(),
        passed=sum(r['ok'] for r in rows), failed=sum(not r['ok'] for r in rows),
        rows=rows), indent=2) + '\n')
    return int(any(not r['ok'] for r in rows))


if __name__ == '__main__':
    raise SystemExit(main())

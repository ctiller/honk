#!/usr/bin/env python3
"""Check loader identity against the process directory, regardless of PWD."""
from pathlib import Path
import argparse
import hashlib
import json
import os
import subprocess


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--honkc', type=Path, required=True)
    parser.add_argument('--repo-root', type=Path, default=Path(__file__).resolve().parents[4])
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    root = args.repo_root.resolve()
    compiler = args.honkc.resolve(strict=True)
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    rows = []
    for pwd in ['unset', 'actual', 'stale', 'empty']:
        for stdlib in ['relative', 'absolute', 'flag']:
            for source in ['relative', 'absolute']:
                env = {key: value for key, value in os.environ.items() if not key.startswith('HONKC_')}
                env.pop('GOOSE_STDLIB', None)
                env.pop('HONK_STDLIB', None)
                env.pop('PWD', None)
                if pwd != 'unset':
                    env['PWD'] = {'actual': str(root), 'stale': '/', 'empty': ''}[pwd]
                if stdlib == 'absolute':
                    env['HONK_STDLIB'] = str(root / 'stdlib')
                case = './stdlib/prelude.honk' if source == 'relative' else str(root / 'stdlib/prelude.honk')
                command = [str(compiler), 'check', case]
                if stdlib == 'flag':
                    command += ['--stdlib', str(root / 'stdlib')]
                result = subprocess.run(command, cwd=root, env=env, text=True,
                                        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=45)
                name = '-'.join([pwd, stdlib, source])
                (output / (name + '.stdout')).write_text(result.stdout)
                (output / (name + '.stderr')).write_text(result.stderr)
                rows.append(dict(name=name, status=result.returncode, ok=result.returncode == 0,
                                 duplicate_argc='ambiguous call to platform::argc' in result.stderr,
                                 command=command))
    report = dict(compiler=str(compiler), compiler_sha256=hashlib.sha256(compiler.read_bytes()).hexdigest(),
                  root=str(root), rows=rows, passed=sum(row['ok'] for row in rows))
    (output / 'results.json').write_text(json.dumps(report, indent=2) + '\n')
    print(f"loader current-directory checks: {report['passed']}/{len(rows)} passed")
    raise SystemExit(0 if all(row['ok'] for row in rows) else 1)


if __name__ == '__main__':
    main()

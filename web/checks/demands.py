#!/usr/bin/env python3
"""Mutation checks: protocol demands must bind implementations and check results."""
import argparse
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--compiler', type=Path, required=True)
    args = parser.parse_args()
    compiler = str(args.compiler.resolve())
    with tempfile.TemporaryDirectory(prefix='honk-demand-check-') as temporary:
        root = Path(temporary)
        shutil.copytree(ROOT / 'web', root / 'web')
        (root / 'stdlib').symlink_to(ROOT / 'stdlib', target_is_directory=True)
        (root / 'ports').symlink_to(ROOT / 'ports', target_is_directory=True)

        def build(source, name):
            return subprocess.run([compiler, 'build', '--trust=unverified', '-O0', '--backend', 'x64', source,
                                   '-o', str(root / name)], cwd=root, capture_output=True, text=True, timeout=60)

        for path, declaration in [('web/tls/record.honk', 'pub fn send_record('),
                                  ('web/server/http.honk', 'pub fn parse('),
                                  ('web/http2/frame.honk', 'pub fn receive(')]:
            target = root / path
            original = target.read_text()
            assert original.count(declaration) == 1
            target.write_text(original.replace(declaration, declaration[:-1] + '_missing('))
            result = build('web/server/https.honk', 'missing')
            target.write_text(original)
            assert result.returncode != 0 and 'unimplemented' in result.stderr.lower(), (path, result.stdout, result.stderr)

        result = build('web/checks/demand_contract.honk', 'correct')
        assert result.returncode == 0, result.stderr
        subprocess.run([root / 'correct'], check=True, timeout=5)
        target = root / 'web/server/http.honk'
        original = target.read_text()
        assert original.count('bad.status = 0;') == 1
        target.write_text(original.replace('bad.status = 0;', 'bad.status = 999;'))
        result = build('web/checks/demand_contract.honk', 'incorrect')
        assert result.returncode == 0, result.stderr
        result = subprocess.run([root / 'incorrect'], capture_output=True, text=True, timeout=5)
        assert result.returncode != 0 and 'contract' in result.stderr.lower(), (result.returncode, result.stdout, result.stderr)
    print('TLS/HTTP implementation demands reject missing bodies; inherited HTTP postcondition rejects a mutated result')


if __name__ == '__main__':
    main()

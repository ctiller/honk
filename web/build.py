#!/usr/bin/env python3
"""Build a self-contained Honk website bundle without installing a service.

  python3 web/build.py --compiler /path/to/honkc --output /tmp/honk-site

The output contains the Honk executable, static assets and systemd unit templates.
Use web/deploy/install-user.sh with the bundle and exported credentials to serve
on port 9443 without sudo; forward public TCP 443 to that port. The user service
manager needs lingering enabled for service after logout and reboot. Legacy
system-wide installation on port 443 is available through web/deploy/install.sh.
The RSA key format is 256 bytes of big-endian modulus followed by 256 bytes of
private exponent; chain.der contains leaf-first concatenated DER certificates.
The optional third credential is a persistent 32-byte random session-ticket key.
Replacing it invalidates outstanding tickets; tickets expire after one hour.
The server never loads libcrypto or libssl. Python is used only by build/check tools.
"""
import argparse
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--compiler', required=True, type=Path)
    p.add_argument('--output', required=True, type=Path)
    p.add_argument('--backend', choices=['c', 'x64'], default='x64')
    args = p.parse_args()
    output = args.output.resolve()
    if output.exists():
        p.error('output must be a new directory')
    compiler = args.compiler.resolve()
    subprocess.run([sys.executable, str(ROOT / 'web/build_site.py')], check=True)
    output.mkdir(parents=True)
    (output / 'bin').mkdir()
    command = [str(compiler), 'build', '--trust=unverified', '-O0']
    if args.backend == 'x64':
        command += ['--backend', 'x64']
    command += ['web/server/https.honk', '-o', str(output / 'bin/honk-https')]
    subprocess.run(command, cwd=ROOT, check=True)
    shutil.copytree(ROOT / 'web/site', output / 'web/site')
    shutil.copytree(ROOT / 'web/deploy', output / 'systemd')
    shutil.copy2(ROOT / 'LICENSE', output / 'LICENSE')
    print(f'Bundle ready: {output}; no services installed or enabled')


if __name__ == '__main__':
    main()

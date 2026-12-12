#!/usr/bin/env python3
"""Build and check the native website, using disposable localhost credentials.

Requires Python cryptography, markdown-it-py and h2. The output must be a new
directory. The listener checks need localhost port 8443 to be free.
"""
import argparse
from pathlib import Path
import socket
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--compiler', required=True, type=Path)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    compiler, output = args.compiler.resolve(), args.output.resolve()
    if output.exists():
        parser.error('output must be a new directory')
    output.mkdir(parents=True)

    def run(*command):
        subprocess.run([str(x) for x in command], cwd=ROOT, check=True)

    def check(name, *arguments):
        run(sys.executable, ROOT / 'web/checks' / (name + '.py'), *arguments)

    for name in ['crypto', 'crypto_tool', 'rsa', 'hpack', 'socket_effects', 'socket_native', 'roundtrip']:
        run(compiler, 'build', '--trust=unverified', '-O0', '--backend', 'x64',
            ROOT / 'web/checks' / (name + '.honk'), '-o', output / name)
    run(output / 'roundtrip')
    check('demands', '--compiler', compiler)
    run(output / 'socket_effects')
    check('sockets', output / 'socket_native')
    run(output / 'crypto')
    check('differential', output / 'crypto_tool')
    check('header_compression', output / 'hpack')
    credentials = output / 'credentials'
    check('rsa', output / 'rsa', credentials)
    bundle = output / 'bundle'
    run(sys.executable, ROOT / 'web/build.py', '--compiler', compiler,
        '--backend', 'x64', '--output', bundle)
    check('activation', bundle, credentials)
    check('assets', bundle, credentials)
    check('access', bundle, credentials)
    check('log_rotation')
    check('tls_state', bundle, credentials)
    check('resumption', bundle, credentials)
    check('http2', bundle, credentials)

    # Refuse an occupied port before starting our listener; never stop another
    # process or accidentally run the probes against it.
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 8443))
    with (output / 'listener.log').open('wb') as log:
        server = subprocess.Popen([str(bundle / 'bin/honk-https'),
                                   str(credentials / 'localhost.key'),
                                   str(credentials / 'localhost.der')],
                                  cwd=bundle, stdout=log, stderr=log)
        try:
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('listener exited; see listener.log')
                try:
                    with socket.create_connection(('127.0.0.1', 8443), timeout=0.1):
                        break
                except ConnectionRefusedError:
                    time.sleep(0.05)
            else:
                raise RuntimeError('listener did not start; see listener.log')
            check('https', credentials / 'localhost.pem')
        finally:
            server.terminate()
            try:
                server.wait(timeout=5)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()
    print(f'Native website checks passed: {bundle}')


if __name__ == '__main__':
    main()

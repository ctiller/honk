#!/usr/bin/env python3
"""Run an installed h2spec against disposable native socket-activated workers.

  python3 web/checks/conformance.py <bundle> <localhost-credentials> \
      --h2spec /path/to/h2spec --output /new/report/directory

The executable is an external test dependency; never a serving dependency.
The listening socket is ephemeral and loopback-only. All TLS and HTTP processing
runs in the bundle's Honk executable. GODEBUG enables TLS 1.3 in older h2spec builds.
"""
import argparse
import os
from pathlib import Path
import socket
import subprocess
import threading


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('bundle', type=Path)
    p.add_argument('credentials', type=Path)
    p.add_argument('--h2spec', type=Path, required=True)
    p.add_argument('--output', type=Path, required=True)
    args = p.parse_args()
    bundle, credentials, output = args.bundle.resolve(), args.credentials.resolve(), args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    workers, failures = [], []
    stopping = threading.Event()
    with socket.socket() as listener, (output / 'workers.jsonl').open('ab', buffering=0) as log:
        listener.bind(('127.0.0.1', 0))
        listener.listen()
        listener.settimeout(0.2)

        def serve():
            try:
                while not stopping.is_set():
                    try:
                        peer, _ = listener.accept()
                    except socket.timeout:
                        continue
                    with peer:
                        worker = subprocess.Popen([str(bundle / 'bin/honk-https'), '--connection',
                            str(credentials / 'localhost.key'), str(credentials / 'localhost.der')],
                            cwd=bundle, stdin=peer, stdout=log, stderr=log)
                        workers.append(worker)
            except Exception as error:
                failures.append(error)

        thread = threading.Thread(target=serve)
        thread.start()
        try:
            with (output / 'results.txt').open('wb') as results:
                result = subprocess.run([str(args.h2spec.resolve()), '-t', '-k', '-p',
                    str(listener.getsockname()[1]), '-o', '2', '-j', str(output / 'results.xml')],
                    stdout=results, stderr=subprocess.STDOUT, timeout=300,
                    env=dict(os.environ, GODEBUG='tls13=1'))
            if failures:
                raise failures[0]
            print(f'h2spec exit {result.returncode}; reports: {output}')
            result.check_returncode()
        finally:
            stopping.set()
            thread.join(timeout=2)
            for worker in workers:
                if worker.poll() is None:
                    worker.terminate()
                worker.wait(timeout=5)


if __name__ == '__main__':
    main()

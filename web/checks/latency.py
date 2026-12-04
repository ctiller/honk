#!/usr/bin/env python3
"""Measure a socket-activated Honk server with certificate verification enabled.

Uses a socket pair to isolate server time from network latency. Handshake time
includes process startup and key loading. Credentials contain server.key and
chain.der; use --ca for a test certificate, otherwise system trust is used.
"""
import argparse
import json
from pathlib import Path
import socket
import ssl
import statistics
import subprocess
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('bundle', type=Path)
    parser.add_argument('credentials', type=Path)
    parser.add_argument('--hostname', required=True)
    parser.add_argument('--ca', type=Path)
    parser.add_argument('--samples', type=int, default=3)
    parser.add_argument('--route', choices=['/', '/style.css', '/spec', '/license'], default='/')
    args = parser.parse_args()
    if args.samples < 1:
        parser.error('samples must be positive')
    bundle, credentials = args.bundle.resolve(), args.credentials.resolve()
    ctx = ssl.create_default_context(cafile=str(args.ca) if args.ca else None)
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    ctx.set_alpn_protocols(['http/1.1'])
    samples = []
    for _ in range(args.samples):
        client, server = socket.socketpair()
        started = time.perf_counter()
        process = subprocess.Popen([str(bundle / 'bin/honk-https'), '--connection',
                                    str(credentials / 'server.key'), str(credentials / 'chain.der')],
                                   cwd=bundle, stdin=server, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        server.close()
        try:
            client.settimeout(20)
            with ctx.wrap_socket(client, server_hostname=args.hostname) as connection:
                established = time.perf_counter()
                connection.sendall(f'GET {args.route} HTTP/1.1\r\nHost: {args.hostname}\r\n\r\n'.encode())
                first = connection.recv(65536)
                first_byte = time.perf_counter()
                response = bytearray(first)
                while data := connection.recv(65536):
                    response.extend(data)
                finished = time.perf_counter()
                assert response.startswith(b'HTTP/1.1 200 ')
                headers, body = response.split(b'\r\n\r\n', 1)
                length = next(int(line.split(b':', 1)[1]) for line in headers.split(b'\r\n')
                              if line.lower().startswith(b'content-length:'))
                assert length == len(body)
                samples.append({'handshake_s': established - started,
                                'first_byte_s': first_byte - started,
                                'total_s': finished - started, 'body_bytes': len(body)})
            out, err = process.communicate(timeout=5)
            assert process.returncode == 0, err
            records = [json.loads(line) for line in out.splitlines()]
            assert len(records) == 2 and records[-1]['event'] == 'request'
        finally:
            client.close()
            if process.poll() is None:
                process.kill()
            process.wait()
    print(json.dumps({'samples': samples,
                      'median': {key: statistics.median(sample[key] for sample in samples)
                                 for key in samples[0]}}, indent=2))


if __name__ == '__main__':
    main()

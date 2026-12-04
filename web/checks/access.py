#!/usr/bin/env python3
"""Check access records against real TLS responses and hostile request bytes."""
import argparse
import json
from pathlib import Path
import socket
import ssl
import subprocess


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('bundle', type=Path)
    p.add_argument('credentials', type=Path)
    args = p.parse_args()
    bundle, creds = args.bundle.resolve(), args.credentials.resolve()
    ctx = ssl.create_default_context(cafile=str(creds / 'localhost.pem'))
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    cases = [
        (b'GET / HTTP/1.1\r\nHost: localhost\r\nUser-Agent: metrics-test\r\nX-Forwarded-For: 192.0.2.99\r\n\r\n', 200, '/'),
        (b'HEAD /spec HTTP/1.1\r\nHost: localhost\r\n\r\n', 200, '/spec'),
        (b'GET /missing?secret=never-log HTTP/1.1\r\nHost: localhost\r\nCookie: never-log\r\nAuthorization: never-log\r\nUser-Agent: evil"\\\t\xff\r\n\r\n', 404, '/missing'),
        (b'POST / HTTP/1.1\r\nHost: localhost\r\n\r\n', 405, '/'),
        (b'GET / HTTP/1.1\r\n\r\n', 400, '/'),
        (b'GET /' + b'x' * 600 + b' HTTP/1.1\r\nHost: localhost\r\nUser-Agent: ' + b'y' * 600 + b'\r\n\r\n', 404, '/' + 'x' * 511),
        (None, 0, ''),
    ]
    for request, status, path in cases:
        with socket.socket() as listener:
            listener.bind(('127.0.0.1', 0))
            listener.listen()
            client = socket.create_connection(listener.getsockname(), timeout=10)
            peer, _ = listener.accept()
        process = subprocess.Popen([str(bundle / 'bin/honk-https'), '--connection',
                                    str(creds / 'localhost.key'), str(creds / 'localhost.der')],
                                   cwd=bundle, stdin=peer, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        peer.close()
        response = bytearray()
        try:
            if request is None:
                client.sendall(b'not TLS')
                client.shutdown(socket.SHUT_WR)
                client.close()
            else:
                with ctx.wrap_socket(client, server_hostname='localhost') as connection:
                    connection.sendall(request)
                    while data := connection.recv(65536):
                        response.extend(data)
                assert response.startswith(f'HTTP/1.1 {status} '.encode()), response[:80]
            out, err = process.communicate(timeout=10)
            assert process.returncode == 0, err
            rows = [json.loads(line) for line in out.splitlines()]
            assert len(rows) == 2, ('expected connection and completion records', out)
            start, end = rows
            assert start['event'] == 'connection'
            assert end['event'] == ('request' if request else 'tls_error')
            assert start['connection_id'] == end['connection_id']
            assert end['peer_ip'] == '127.0.0.1'
            assert end['status'] == status and end['path'] == path
            assert end['response_bytes'] == len(response)
            assert end['elapsed_ms'] >= end['handshake_ms'] >= 0
            assert 0 <= end['request_ms'] <= end['elapsed_ms']
            assert end['recorded_at_ms'] >= end['timestamp_ms']
            assert end['timestamp_ms'] > 1_700_000_000_000
            assert b'never-log' not in out and b'192.0.2.99' not in out
            if request and b'evil' in request:
                assert end['user_agent'] == 'evil"\\\t\xff'
            assert all(len(line) < 8192 for line in out.splitlines())
        finally:
            client.close()
            if process.poll() is None:
                process.kill()
            process.wait()
    print('Access logs: real peer, response bytes, HEAD/errors, TLS rejection, escaping and secret omission passed')


if __name__ == '__main__':
    main()

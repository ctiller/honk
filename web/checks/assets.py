#!/usr/bin/env python3
"""Check static page, image and PDF GET/HEAD bytes, MIME and CSP in both HTTP stacks."""
import argparse
from pathlib import Path
import socket
import ssl
import subprocess

import h2.config
import h2.connection
import h2.events


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('bundle', type=Path)
    parser.add_argument('credentials', type=Path)
    args = parser.parse_args()
    bundle, credentials = args.bundle.resolve(), args.credentials.resolve()
    assets = [('tour', 'tour.html', 'text/html; charset=utf-8'),
              ('status', 'status.html', 'text/html; charset=utf-8'),
              ('honk.pdf', 'honk.pdf', 'application/pdf'),
              ('mascot.webp', 'mascot.webp', 'image/webp'),
              ('favicon.ico', 'favicon.ico', 'image/vnd.microsoft.icon')]
    for protocol in ['http/1.1', 'h2']:
        ctx = ssl.create_default_context(cafile=str(credentials / 'localhost.pem'))
        ctx.set_alpn_protocols([protocol])
        for name, file, mime in assets:
            for method in ['GET', 'HEAD']:
                client, server = socket.socketpair()
                process = subprocess.Popen([str(bundle / 'bin/honk-https'), '--connection',
                    str(credentials / 'localhost.key'), str(credentials / 'localhost.der')],
                    cwd=bundle, stdin=server, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                server.close()
                try:
                    client.settimeout(10)
                    with ctx.wrap_socket(client, server_hostname='localhost') as tls:
                        assert tls.selected_alpn_protocol() == protocol
                        body = bytearray()
                        if protocol == 'http/1.1':
                            tls.sendall(f'{method} /{name} HTTP/1.1\r\nHost: localhost\r\n\r\n'.encode())
                            while piece := tls.recv(65536):
                                body.extend(piece)
                            raw, body = bytes(body).split(b'\r\n\r\n', 1)
                            lines = raw.decode().split('\r\n')
                            assert lines[0].startswith('HTTP/1.1 200 '), lines[0]
                            headers = dict(line.lower().split(': ', 1) for line in lines[1:])
                        else:
                            conn = h2.connection.H2Connection(config=h2.config.H2Configuration(header_encoding='utf-8'))
                            conn.initiate_connection()
                            conn.send_headers(1, [(':method', method), (':scheme', 'https'),
                                (':authority', 'localhost'), (':path', '/' + name)], end_stream=True)
                            tls.sendall(conn.data_to_send())
                            ended = False
                            headers = {}
                            while not ended:
                                data = tls.recv(65536)
                                assert data, 'premature EOF'
                                for event in conn.receive_data(data):
                                    if isinstance(event, h2.events.ResponseReceived):
                                        headers = dict(event.headers)
                                        assert headers[':status'] == '200', headers
                                    elif isinstance(event, h2.events.DataReceived):
                                        body.extend(event.data)
                                        conn.acknowledge_received_data(event.flow_controlled_length, event.stream_id)
                                    elif isinstance(event, h2.events.StreamEnded):
                                        ended = True
                                    elif isinstance(event, (h2.events.StreamReset, h2.events.ConnectionTerminated)):
                                        raise AssertionError(event)
                                if pending := conn.data_to_send():
                                    tls.sendall(pending)
                            conn.close_connection()
                            tls.sendall(conn.data_to_send())
                        expected = (bundle / 'web/site' / file).read_bytes()
                        assert headers['content-type'] == mime, headers
                        assert int(headers['content-length']) == len(expected)
                        assert bytes(body) == (expected if method == 'GET' else b'')
                        assert "img-src 'self'" in headers['content-security-policy']
                    out, err = process.communicate(timeout=5)
                    assert process.returncode == 0, err
                finally:
                    client.close()
                    if process.poll() is None:
                        process.kill()
                    process.wait()
    print('Static page, image and PDF GET and HEAD passed through HTTP/1.1 and HTTP/2')


if __name__ == '__main__':
    main()

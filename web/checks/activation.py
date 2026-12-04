#!/usr/bin/env python3
"""Exercise the actual per-connection executable with an inherited socket."""
import argparse
import json
from html.parser import HTMLParser
from pathlib import Path
import socket
import ssl
import subprocess


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('bundle', type=Path)
    p.add_argument('credentials', type=Path)
    args = p.parse_args()
    bundle, credentials = args.bundle.resolve(), args.credentials.resolve()
    ctx = ssl.create_default_context(cafile=str(credentials / 'localhost.pem'))
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    ctx.set_alpn_protocols(['http/1.1'])
    for route in ['/', '/style.css', '/spec', '/license']:
        client, server = socket.socketpair()
        process = subprocess.Popen([str(bundle / 'bin/honk-https'), '--connection',
                                    str(credentials / 'localhost.key'), str(credentials / 'localhost.der')],
                                   cwd=bundle, stdin=server, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        server.close()
        try:
            client.settimeout(10)
            with ctx.wrap_socket(client, server_hostname='localhost') as connection:
                connection.sendall(f'GET {route} HTTP/1.1\r\nHost: localhost\r\n\r\n'.encode())
                response = bytearray()
                while piece := connection.recv(65536):
                    response.extend(piece)
            out, err = process.communicate(timeout=5)
            assert process.returncode == 0, (process.returncode, err)
            records = [json.loads(line) for line in out.splitlines()]
            assert len(records) == 2 and records[-1]['event'] == 'request'
            assert records[-1]['path'] == route and records[-1]['status'] == 200
            assert records[-1]['response_bytes'] == len(response)
            header, body = bytes(response).split(b'\r\n\r\n', 1)
            assert header.startswith(b'HTTP/1.1 200 ')
            length = next(int(line.split(b':', 1)[1]) for line in header.split(b'\r\n') if line.lower().startswith(b'content-length:'))
            assert len(body) == length
            if route == '/spec':
                assert len(body) > 400000 and b'Language specification' in body
        finally:
            client.close()
            if process.poll() is None:
                process.kill()
            process.wait()
    class Links(HTMLParser):
        def __init__(self):
            super().__init__()
            self.ids = set()
            self.links = []
        def handle_starttag(self, tag, attrs):
            attrs = dict(attrs)
            if 'id' in attrs:
                assert attrs['id'] not in self.ids, ('duplicate id', attrs['id'])
                self.ids.add(attrs['id'])
            if tag == 'a' and attrs.get('href', '').startswith('#'):
                self.links.append(attrs['href'][1:])
    document = Links()
    document.feed((bundle / 'web/site/spec.html').read_text())
    assert all(link in document.ids for link in document.links)
    print(f'4 socket-activated HTTPS routes and {len(document.links)} specification anchors passed')


if __name__ == '__main__':
    main()

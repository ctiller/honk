#!/usr/bin/env python3
"""TLS interoperability and rejection probes against the Honk server."""
import argparse
import errno
import socket
import ssl


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('certificate')
    p.add_argument('--port', type=int, default=8443)
    args = p.parse_args()
    ctx = ssl.create_default_context(cafile=args.certificate)
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    ctx.set_alpn_protocols(['h2', 'http/1.1'])

    def exchange(request, expected=200):
        with socket.create_connection(('127.0.0.1', args.port), timeout=5) as raw:
            with ctx.wrap_socket(raw, server_hostname='localhost') as s:
                assert s.version() == 'TLSv1.3'
                assert s.cipher()[0] == 'TLS_CHACHA20_POLY1305_SHA256'
                assert s.selected_alpn_protocol() == 'http/1.1'
                s.sendall(request)
                result = bytearray()
                while piece := s.recv(65536):
                    result.extend(piece)
                assert result.startswith(f'HTTP/1.1 {expected} '.encode()), result[:80]
                return bytes(result)

    cases = [(b'GET / HTTP/1.1\r\nHost: localhost\r\n\r\n', 200),
             (b'HEAD / HTTP/1.1\r\nHost: localhost\r\n\r\n', 200),
             (b'GET /style.css HTTP/1.1\r\nHost: localhost\r\n\r\n', 200),
             (b'GET /../LICENSE HTTP/1.1\r\nHost: localhost\r\n\r\n', 404),
             (b'GET / HTTP/1.1\r\n\r\n', 400),
             (b'GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n', 400),
             (b'POST / HTTP/1.1\r\nHost: a\r\n\r\n', 405),
             (b'GET / HTTP/1.1\r\nHost: a\r\nContent-Length: 0\r\n\r\n', 400)]
    for request, expected in cases:
        response = exchange(request, expected)
        if request.startswith(b'HEAD'):
            assert response.split(b'\r\n\r\n', 1)[1] == b''

    incoming, outgoing = ssl.MemoryBIO(), ssl.MemoryBIO()
    client = ctx.wrap_bio(incoming, outgoing, server_side=False, server_hostname='localhost')
    try:
        client.do_handshake()
    except ssl.SSLWantReadError:
        pass
    hello = outgoing.read()
    assert hello[0] == 22 and int.from_bytes(hello[3:5], 'big') == len(hello) - 5
    # Refragment one ClientHello into several independently framed TLS records.
    with socket.create_connection(('127.0.0.1', args.port), timeout=5) as s:
        body = hello[5:]
        cuts = [0, 1, 3, 8, len(body)]
        for a, b in zip(cuts, cuts[1:]):
            s.sendall(b'\x16\x03\x01' + (b - a).to_bytes(2, 'big') + body[a:b])
        while True:
            try:
                client.do_handshake()
                s.sendall(outgoing.read())
                break
            except ssl.SSLWantReadError:
                if outgoing.pending:
                    s.sendall(outgoing.read())
                chunk = s.recv(65536)
                assert chunk
                incoming.write(chunk)
        client.write(cases[0][0])
        s.sendall(outgoing.read())
        result = bytearray()
        while True:
            try:
                data = client.read(65536)
                if not data:
                    break
                result.extend(data)
            except ssl.SSLWantReadError:
                data = s.recv(65536)
                if not data:
                    incoming.write_eof()
                else:
                    incoming.write(data)
        assert result.startswith(b'HTTP/1.1 200 ')

    # Record and handshake truncations must close, without taking down the listener.
    malformed = [b'\x16\x03\x03\xff\xff', b'\x17\x03\x03\x00\x01x',
                 b'\x16\x03\x03\x00\x04\x01\xff\xff\xff',
                 hello[:5], hello[:-1], b'GET / HTTP/1.1\r\n\r\n']
    for data in malformed:
        with socket.create_connection(('127.0.0.1', args.port), timeout=5) as s:
            s.sendall(data)
            try:
                s.shutdown(socket.SHUT_WR)
            except OSError as error:
                # Rejection may close the peer before our half-close arrives.
                if error.errno != errno.ENOTCONN:
                    raise
            try:
                assert not s.recv(65536)
            except ConnectionResetError:
                pass
    exchange(cases[0][0])
    print('8 HTTPS routes/errors, fragmented ClientHello, 6 malformed records and listener recovery passed')


if __name__ == '__main__':
    main()

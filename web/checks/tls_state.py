#!/usr/bin/env python3
"""Falsify Finished verification and exercise authenticated TLS KeyUpdate."""
import argparse
import hashlib
import os
from pathlib import Path
import socket
import ssl
import subprocess
import tempfile
from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
from cryptography.hazmat.primitives.kdf.hkdf import HKDFExpand


def expand(secret, label, size):
    label = b'tls13 ' + label
    info = size.to_bytes(2, 'big') + bytes([len(label)]) + label + b'\x00'
    return HKDFExpand(algorithm=hashes.SHA256(), length=size, info=info).derive(secret)


def nonce(secret, sequence):
    iv = expand(secret, b'iv', 12)
    return (int.from_bytes(iv, 'big') ^ sequence).to_bytes(12, 'big')


def encrypt(secret, sequence, kind, body):
    plain = body + bytes([kind])
    header = b'\x17\x03\x03' + (len(plain) + 16).to_bytes(2, 'big')
    return header + ChaCha20Poly1305(expand(secret, b'key', 32)).encrypt(nonce(secret, sequence), plain, header)


def decrypt(secret, sequence, record):
    plain = ChaCha20Poly1305(expand(secret, b'key', 32)).decrypt(nonce(secret, sequence), record[5:], record[:5])
    plain = plain.rstrip(b'\x00')
    return plain[-1], plain[:-1]


def read_record(sock):
    def exact(n):
        data = b''
        while len(data) < n:
            piece = sock.recv(n - len(data))
            if not piece:
                raise EOFError()
            data += piece
        return data
    header = exact(5)
    return header + exact(int.from_bytes(header[3:5], 'big'))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('bundle', type=Path)
    p.add_argument('credentials', type=Path)
    args = p.parse_args()
    bundle, credentials = args.bundle.resolve(), args.credentials.resolve()
    for mode in ['finished', 'record-tag', 'key-update']:
        with tempfile.TemporaryDirectory(prefix='honk-tls-check-') as temporary:
            keylog = Path(temporary) / 'keys'
            keylog.touch(mode=0o600)
            ctx = ssl.create_default_context(cafile=str(credentials / 'localhost.pem'))
            ctx.minimum_version = ssl.TLSVersion.TLSv1_3
            ctx.keylog_filename = str(keylog)
            ctx.set_alpn_protocols(['http/1.1'])
            incoming, outgoing = ssl.MemoryBIO(), ssl.MemoryBIO()
            client = ctx.wrap_bio(incoming, outgoing, server_hostname='localhost')
            sock, peer = socket.socketpair()
            process = subprocess.Popen([str(bundle / 'bin/honk-https'), '--connection',
                                        str(credentials / 'localhost.key'), str(credentials / 'localhost.der')],
                                       cwd=bundle, stdin=peer, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            peer.close()
            sock.settimeout(10)
            try:
                while True:
                    try:
                        client.do_handshake()
                        final = outgoing.read()
                        break
                    except ssl.SSLWantReadError:
                        if outgoing.pending:
                            sock.sendall(outgoing.read())
                        chunk = sock.recv(65536)
                        assert chunk
                        incoming.write(chunk)
                secrets = {row.split()[0]: bytes.fromhex(row.split()[2]) for row in keylog.read_text().splitlines() if row and not row.startswith('#')}
                client_secret = secrets['CLIENT_TRAFFIC_SECRET_0']
                server_secret = secrets['SERVER_TRAFFIC_SECRET_0']
                if mode == 'finished':
                    offset = 0
                    while final[offset] == 20:
                        end = offset + 5 + int.from_bytes(final[offset + 3:offset + 5], 'big')
                        sock.sendall(final[offset:end])
                        offset = end
                    hs = secrets['CLIENT_HANDSHAKE_TRAFFIC_SECRET']
                    kind, body = decrypt(hs, 0, final[offset:])
                    assert kind == 22 and body[:4] == b'\x14\x00\x00\x20'
                    bad = body[:4] + bytes([body[4] ^ 1]) + body[5:]
                    # A valid AEAD tag around an incorrect Finished must still fail.
                    sock.sendall(encrypt(hs, 0, kind, bad))
                else:
                    sock.sendall(final)
                request = b'GET / HTTP/1.1\r\nHost: localhost\r\n\r\n'
                if mode == 'key-update':
                    sock.sendall(encrypt(client_secret, 0, 22, b'\x18\x00\x00\x01\x01'))
                    assert decrypt(server_secret, 0, read_record(sock)) == (22, b'\x18\x00\x00\x01\x00')
                    client_secret = expand(client_secret, b'traffic upd', 32)
                    server_secret = expand(server_secret, b'traffic upd', 32)
                    sock.sendall(encrypt(client_secret, 0, 23, request))
                    result = b''
                    sequence = 0
                    while True:
                        kind, body = decrypt(server_secret, sequence, read_record(sock))
                        sequence += 1
                        if kind == 21:
                            assert body == b'\x01\x00'
                            break
                        assert kind == 23
                        result += body
                    assert result.startswith(b'HTTP/1.1 200 ')
                else:
                    record = encrypt(client_secret, 0, 23, request)
                    if mode == 'record-tag':
                        record = record[:-1] + bytes([record[-1] ^ 1])
                    try:
                        sock.sendall(record)
                        received = read_record(sock)
                        # A close alert is fine; authenticated application data is not.
                        if received:
                            kind, body = decrypt(server_secret, 0, received)
                            assert kind == 21
                    except (BrokenPipeError, ConnectionResetError, EOFError):
                        pass
                _, err = process.communicate(timeout=10)
                assert process.returncode == 0, err
            finally:
                sock.close()
                if process.poll() is None:
                    process.kill()
                process.wait()
    print('Wrong Finished with valid AEAD, damaged record tag, and bidirectional KeyUpdate checks passed')


if __name__ == '__main__':
    main()

#!/usr/bin/env python3
"""Resume OpenSSL TLS sessions across independent Honk worker processes."""
import argparse
import json
import hashlib
import hmac
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305
from pathlib import Path
import socket
import ssl
import subprocess
import tempfile
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('bundle', type=Path)
    parser.add_argument('credentials', type=Path)
    args = parser.parse_args()
    bundle, creds = args.bundle.resolve(), args.credentials.resolve()
    ctx = ssl.create_default_context(cafile=str(creds / 'localhost.pem'))
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    ctx.set_alpn_protocols(['http/1.1'])
    with tempfile.TemporaryDirectory() as directory:
        key = Path(directory) / 'ticket.key'
        key.write_bytes(bytes(range(32)))

        def exchange(session=None):
            client, peer = socket.socketpair()
            process = subprocess.Popen([str(bundle / 'bin/honk-https'), '--connection',
                                        str(creds / 'localhost.key'), str(creds / 'localhost.der'), str(key)],
                                       cwd=bundle, stdin=peer, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            peer.close()
            try:
                client.settimeout(10)
                start = time.monotonic()
                with ctx.wrap_socket(client, server_hostname='localhost', session=session) as tls:
                    elapsed = time.monotonic() - start
                    reused = tls.session_reused
                    tls.sendall(b'GET / HTTP/1.1\r\nHost: localhost\r\n\r\n')
                    response = bytearray()
                    while data := tls.recv(65536):
                        response.extend(data)
                    next_session = tls.session
                    assert next_session.has_ticket, 'server did not issue a resumption ticket'
                assert response.startswith(b'HTTP/1.1 200 ')
                out, err = process.communicate(timeout=5)
                assert process.returncode == 0, err
                logs = [json.loads(line) for line in out.splitlines()]
                assert logs[-1]['resumed'] == reused
                return next_session, reused, elapsed
            finally:
                client.close()
                if process.poll() is None:
                    process.kill()
                process.wait()

        session, reused, full = exchange()
        assert not reused
        session, reused, resumed = exchange(session)
        assert reused, 'ticket was not accepted by a fresh worker'
        _, reused, _ = exchange(session)
        assert reused, 'a resumed session must itself issue a usable ticket'
        incoming, outgoing = ssl.MemoryBIO(), ssl.MemoryBIO()
        bio = ctx.wrap_bio(incoming, outgoing, server_hostname='localhost', session=session)
        try:
            bio.do_handshake()
        except ssl.SSLWantReadError:
            pass
        wire = outgoing.read()
        assert wire[0] == 22
        hello = bytearray(wire[5:])
        at = 39 + hello[38]
        at += 2 + int.from_bytes(hello[at:at + 2], 'big')
        at += 1 + hello[at]
        extension_length = at
        at += 2
        extensions = {}
        while at < len(hello):
            kind = int.from_bytes(hello[at:at + 2], 'big')
            size = int.from_bytes(hello[at + 2:at + 4], 'big')
            extensions[kind] = (at + 4, size)
            at += 4 + size
        psk_at, _ = extensions[41]
        ticket_length = int.from_bytes(hello[psk_at + 2:psk_at + 4], 'big')
        ticket_at = psk_at + 4
        ticket = bytes(hello[ticket_at:ticket_at + ticket_length])

        def probe(ch, fallback):
            client, peer = socket.socketpair()
            process = subprocess.Popen([str(bundle / 'bin/honk-https'), '--connection',
                                        str(creds / 'localhost.key'), str(creds / 'localhost.der'), str(key)],
                                       cwd=bundle, stdin=peer, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            peer.close()
            try:
                client.settimeout(10)
                client.sendall(b'\x16\x03\x01' + len(ch).to_bytes(2, 'big') + ch)
                client.shutdown(socket.SHUT_WR)
                response = client.recv(65536)
                if fallback:
                    assert response.startswith(b'\x16\x03\x03'), 'invalid ticket should fall back to certificates'
                    # ServerHello extension list: supported_versions and key_share, no PSK.
                    while len(response) < 5:
                        response += client.recv(5 - len(response))
                    size = int.from_bytes(response[3:5], 'big')
                    while len(response) < size + 5:
                        chunk = client.recv(size + 5 - len(response))
                        assert chunk
                        response += chunk
                    server = response[5:5 + size]
                    at = 44 + server[38]
                    kinds = []
                    while at < len(server):
                        kinds.append(int.from_bytes(server[at:at + 2], 'big'))
                        at += 4 + int.from_bytes(server[at + 2:at + 4], 'big')
                    assert kinds == [43, 51], kinds
                else:
                    assert not response, 'authenticated ticket with wrong binder must be rejected'
                client.close()
                out, err = process.communicate(timeout=10)
                assert process.returncode == 0, err
                assert json.loads(out.splitlines()[-1])['event'] == 'tls_error'
            finally:
                client.close()
                if process.poll() is None:
                    process.kill()
                process.wait()

        altered = hello.copy()
        altered[-1] ^= 1
        probe(altered, False)
        altered = hello.copy()
        altered[ticket_at] ^= 1
        probe(altered, True)
        altered = hello.copy()
        name_at, _ = extensions[0]
        altered[name_at + 5:name_at + 14] = b'otherhost'
        probe(altered, True)
        # Independently decrypt and re-seal ticket metadata, preserving authentication.
        label = b'tls13 honk ticket v1'
        info = b'\x00\x20' + bytes([len(label)]) + label + b'\x00'
        encryption_key = hmac.digest(key.read_bytes(), info + b'\x01', hashlib.sha256)
        aead = ChaCha20Poly1305(encryption_key)
        plain = bytearray(aead.decrypt(ticket[:12], ticket[12:], b'honk tls ticket v1'))
        for offset in (0, 8, 52, 84, 116):
            changed = plain.copy()
            if offset in (0, 8):
                changed[offset:offset + 8] = (1).to_bytes(8, 'big')
            else:
                changed[offset] ^= 1
            sealed = aead.encrypt(ticket[:12], changed, b'honk tls ticket v1')
            altered = hello.copy()
            altered[ticket_at + 12:ticket_at + ticket_length] = sealed
            probe(altered, True)
        # A PSK extension out of final position must be rejected before selection.
        altered = hello.copy() + b'\xfa\xfa\x00\x00'
        altered[1:4] = (len(altered) - 4).to_bytes(3, 'big')
        old_length = int.from_bytes(altered[extension_length:extension_length + 2], 'big')
        altered[extension_length:extension_length + 2] = (old_length + 4).to_bytes(2, 'big')
        probe(altered, False)
        key.write_bytes(bytes(reversed(range(32))))
        _, reused, _ = exchange(session)
        assert not reused, 'rotating the ticket key must invalidate old tickets'
        print(f'TLS resumption, binder/ticket tampering, expiry, scope and key rotation passed: full={full:.4f}s resumed={resumed:.4f}s')


if __name__ == '__main__':
    main()

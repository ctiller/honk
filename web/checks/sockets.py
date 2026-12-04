#!/usr/bin/env python3
"""Check native socket effects over inherited local/TCP sockets and outbound TCP."""
import argparse
from pathlib import Path
import socket
import subprocess


def exchange(peer, child):
    try:
        peer.settimeout(5)
        data = bytearray()
        while len(data) < 4:
            part = peer.recv(4 - len(data))
            assert part, ('early EOF', bytes(data))
            data.extend(part)
        assert data == b'ping', data
        peer.sendall(b'p')
        peer.sendall(b'ong')
        assert peer.recv(1) == b'', 'expected half close'
        peer.shutdown(socket.SHUT_WR)
        out, err = child.communicate(timeout=5)
        assert child.returncode == 0 and not out and not err, (child.returncode, out, err)
    finally:
        peer.close()
        if child.poll() is None:
            child.kill()
        child.wait()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('binary', type=Path)
    binary = str(p.parse_args().binary.resolve())
    client, server = socket.socketpair()
    with server:
        child = subprocess.Popen([binary], stdin=server, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    exchange(client, child)
    for mode in ('accept', 'connect'):
        with socket.socket() as listener:
            listener.bind(('127.0.0.1', 0))
            listener.listen(1)
            port = listener.getsockname()[1]
            command = [binary, mode] + ([str(port)] if mode == 'connect' else [])
            child = subprocess.Popen(command, stdin=listener if mode == 'accept' else subprocess.DEVNULL,
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            try:
                if mode == 'connect':
                    listener.settimeout(5)
                    peer, _ = listener.accept()
                else:
                    peer = socket.create_connection(('127.0.0.1', port), timeout=5)
                exchange(peer, child)
            finally:
                if child.poll() is None:
                    child.kill()
                child.wait()
    print('Native socket effects: errno, entropy, poll, connect, accept, peer IP, half-close and EOF passed')


if __name__ == '__main__':
    main()

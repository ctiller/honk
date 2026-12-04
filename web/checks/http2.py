#!/usr/bin/env python3
"""HTTP/2 interoperability using an independent HPACK/frame implementation."""
import argparse
import json
from pathlib import Path
import socket
import ssl
import subprocess
import tempfile
import os
import h2.connection
import h2.config
import h2.events
import h2.settings


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('bundle', type=Path)
    p.add_argument('credentials', type=Path)
    args = p.parse_args()
    bundle, creds = args.bundle.resolve(), args.credentials.resolve()
    ctx = ssl.create_default_context(cafile=str(creds / 'localhost.pem'))
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    ctx.set_alpn_protocols(['h2', 'http/1.1'])
    with tempfile.TemporaryDirectory() as directory:
        key = Path(directory) / 'ticket.key'
        key.write_bytes(os.urandom(32))
        session = exchange(bundle, creds, ctx, key, None)
        exchange(bundle, creds, ctx, key, session)
    print('HTTP/2 ALPN, resumption, concurrent streams, HPACK, flow control, HEAD, POST/trailers, PING and access logs passed')


def exchange(bundle, creds, ctx, key, session):
    client, peer = socket.socketpair()
    process = subprocess.Popen([str(bundle / 'bin/honk-https'), '--connection',
                                str(creds / 'localhost.key'), str(creds / 'localhost.der'), str(key)],
                               cwd=bundle, stdin=peer, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    peer.close()
    try:
        client.settimeout(10)
        with ctx.wrap_socket(client, server_hostname='localhost', session=session) as tls:
            assert tls.selected_alpn_protocol() == 'h2', 'server did not negotiate HTTP/2'
            assert tls.session_reused == (session is not None)
            connection = h2.connection.H2Connection(config=h2.config.H2Configuration(header_encoding='utf-8', validate_outbound_headers=False))
            connection.initiate_connection()
            # Force the large spec response through repeated stream and connection WINDOW_UPDATEs.
            connection.update_settings({h2.settings.SettingCodes.INITIAL_WINDOW_SIZE: 1024})
            routes = {1: ('GET', '/', 200), 3: ('GET', '/spec', 200),
                      5: ('GET', '/style.css', 200), 7: ('HEAD', '/spec', 200),
                      9: ('GET', '/missing?secret=omitted', 404),
                      11: ('POST', '/', 405), 13: ('POST', '/', 405)}
            for stream, (method, path, _) in routes.items():
                connection.send_headers(stream, [(':method', method), (':scheme', 'https'),
                    (':authority', 'localhost'), (':path', path), ('user-agent', 'h2-metrics-test')], end_stream=stream < 11)
                if stream == 11:
                    connection.send_data(stream, b'body is discarded', end_stream=True)
                if stream == 13:
                    connection.send_data(stream, b'body is discarded', end_stream=False)
                    connection.send_headers(stream, [('x-check', 'trailer')], end_stream=True)
            connection.ping(b'12345678')
            tls.sendall(connection.data_to_send())
            ended, statuses, bodies, lengths = set(), {}, {s: bytearray() for s in routes}, {}
            ping = False
            while len(ended) != len(routes) or not ping:
                data = tls.recv(65536)
                assert data, (ended, statuses)
                for event in connection.receive_data(data):
                    if isinstance(event, h2.events.ResponseReceived):
                        headers = dict(event.headers)
                        statuses[event.stream_id] = int(headers[':status'])
                        lengths[event.stream_id] = int(headers['content-length'])
                        assert 'connection' not in headers
                    elif isinstance(event, h2.events.DataReceived):
                        bodies[event.stream_id].extend(event.data)
                        connection.acknowledge_received_data(event.flow_controlled_length, event.stream_id)
                    elif isinstance(event, h2.events.StreamEnded):
                        ended.add(event.stream_id)
                    elif isinstance(event, h2.events.PingAckReceived):
                        ping = True
                    elif isinstance(event, (h2.events.ConnectionTerminated, h2.events.StreamReset)):
                        raise AssertionError(event)
                pending = connection.data_to_send()
                if pending:
                    tls.sendall(pending)
            for stream, (method, _, expected) in routes.items():
                assert statuses[stream] == expected
                assert len(bodies[stream]) == (0 if method == 'HEAD' else lengths[stream])
            assert bytes(bodies[3]) == (bundle / 'web/site/spec.html').read_bytes()
            assert bytes(bodies[5]) == (bundle / 'web/site/style.css').read_bytes()
            connection.send_headers(15, [(':method', 'BAD,METHOD'), (':scheme', 'https'),
                (':authority', 'localhost'), (':path', '/')], end_stream=True)
            tls.sendall(connection.data_to_send())
            reset = False
            while not reset:
                data = tls.recv(65536)
                assert data
                for event in connection.receive_data(data):
                    if isinstance(event, h2.events.StreamReset):
                        assert event.stream_id == 15 and event.error_code == 1
                        reset = True
                    elif isinstance(event, h2.events.ResponseReceived) and event.stream_id == 15:
                        raise AssertionError('invalid HTTP method token was accepted')
                pending = connection.data_to_send()
                if pending:
                    tls.sendall(pending)
            next_session = tls.session
            assert next_session.has_ticket
            connection.close_connection()
            tls.sendall(connection.data_to_send())
        out, err = process.communicate(timeout=10)
        assert process.returncode == 0, err
        records = [json.loads(line) for line in out.splitlines()]
        requests = [r for r in records if r['event'] == 'request']
        assert len(requests) == len(routes), records
        assert {r['stream_id'] for r in requests} == set(routes)
        assert all(r['protocol'] == 'h2' and r['complete'] for r in requests)
        assert all(0 <= r['request_ms'] <= r['elapsed_ms'] for r in requests)
        assert b'omitted' not in out
        assert all(r['resumed'] == (session is not None) for r in requests)
        return next_session
    finally:
        client.close()
        if process.poll() is None:
            process.kill()
        process.wait()


if __name__ == '__main__':
    main()

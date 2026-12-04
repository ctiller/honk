#!/usr/bin/env python3
"""Differential HPACK checks including every Huffman byte, table churn and invalid encodings."""
import argparse
from pathlib import Path
import random
import subprocess
import tempfile
from hpack import Encoder


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('executable', type=Path)
    args = p.parse_args()
    rng = random.Random(7541)
    with tempfile.TemporaryDirectory() as directory:
        source = Path(directory) / 'headers.bin'

        def run(blocks):
            source.write_bytes(b''.join(len(b).to_bytes(2, 'big') + b for b in blocks))
            return subprocess.run([str(args.executable.resolve()), str(source)], check=True, capture_output=True).stdout

        for huffman in (False, True):
            encoder = Encoder()
            blocks, expected = [], bytearray()
            for i in range(128):
                if i % 16 == 0:
                    encoder.header_table_size = rng.choice([0, 128, 512, 4096])
                fields = [(b':method', b'GET'), (b':path', b'/'),
                          (b'x-every-byte', bytes(range(256))),
                          (b'x-random', rng.randbytes(rng.randrange(1, 400))),
                          (b'x-repeated', b'kept across many requests')]
                blocks.append(encoder.encode(fields, huffman=huffman))
                decoded = b''.join(len(k).to_bytes(2, 'big') + len(v).to_bytes(2, 'big') + k + v for k, v in fields)
                expected.extend(len(decoded).to_bytes(2, 'big') + decoded)
            assert run(blocks) == expected
        invalid = [b'\x80', b'\xff\xff\xff\xff\xff\xff', b'\x3f\xe2\x1f',
                   b'\x82\x20', b'\x00\x81\x00\x00', b'\x00\x84\xff\xff\xff\xff\x00',
                   b'\x00\x7f\xff', b'\xbe']
        for block in invalid:
            assert run([block]) == b'rejected', block.hex()
    print('256 HPACK differential blocks, all Huffman symbols, dynamic table resizing/eviction and malformed encodings passed')


if __name__ == '__main__':
    main()

#!/usr/bin/env python3
"""Exercise retention and an open worker fd across rename and compression."""
import gzip
import importlib.util
import os
from pathlib import Path
import tempfile
import time

module = importlib.util.spec_from_file_location('rotate', Path(__file__).parents[1] / 'deploy/rotate-access.py')
rotation = importlib.util.module_from_spec(module)
module.loader.exec_module(rotation)
with tempfile.TemporaryDirectory() as name:
    directory = Path(name)
    active = directory / 'access.jsonl'
    now = time.time()
    with active.open('ab', buffering=0) as worker:
        worker.write(b'{"event":"connection"}\n')
        rotation.rotate(directory, now)
        worker.write(b'{"event":"request"}\n')
    with active.open('ab') as worker:
        worker.write(b'{"event":"next"}\n')
    rotation.rotate(directory, now + 1)
    assert len(list(directory.glob('*.jsonl'))) == 3
    assert not list(directory.glob('*.gz')), 'compressed before active workers could finish'
    rotation.rotate(directory, now + 120)
    archives = sorted(directory.glob('*.gz'))
    assert len(archives) == 2
    assert gzip.decompress(archives[0].read_bytes()).splitlines() == [b'{"event":"connection"}', b'{"event":"request"}']
    assert gzip.decompress(archives[1].read_bytes()) == b'{"event":"next"}\n'
    unrelated = directory / 'keep.jsonl.gz'
    unrelated.write_bytes(b'keep')
    for path in archives:
        os.utime(path, (now - 91 * 86400, now - 91 * 86400))
    rotation.rotate(directory, now + 121)
    assert not list(directory.glob('access-*.gz')) and unrelated.read_bytes() == b'keep'
print('Rotation preserves active writers, waits before compression, expires old archives and leaves unrelated files')

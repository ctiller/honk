#!/usr/bin/env python3
"""Rotate private access JSONL files without truncating active writers.

Run hourly. Rotate nonempty logs, compress closed archives,
and retain up to 90 days / 512 MiB of archives (oldest removed first).
Each connection lives at most 20 seconds; wait 60 seconds before compression.
Only access.jsonl and access-<UTC timestamp>.jsonl[.gz] are managed here.
"""
import argparse
from datetime import datetime, timezone
import fcntl
import gzip
import os
from pathlib import Path
import re
import shutil
import time

ARCHIVE = re.compile(r'access-\d{8}T\d{12}Z\.jsonl(?:\.gz)?$')


def rotate(directory, now):
    active = directory / 'access.jsonl'
    if active.exists() and not active.is_symlink():
        stat = active.stat()
        if stat.st_size:
            stamp = datetime.fromtimestamp(now, timezone.utc).strftime('%Y%m%dT%H%M%S%fZ')
            archived = directory / f'access-{stamp}.jsonl'
            # Existing processes retain their old fd; new processes open the new file.
            active.rename(archived)
            active.touch(mode=0o600)
            os.utime(archived, (now, now))
    for path in directory.iterdir():
        if not ARCHIVE.fullmatch(path.name) or path.is_symlink():
            continue
        if path.suffix == '.jsonl' and path.stat().st_mtime < now - 60:
            packed = path.with_suffix('.jsonl.gz')
            staged = path.with_suffix('.jsonl.gz.tmp')
            try:
                with path.open('rb') as source, staged.open('wb') as target:
                    with gzip.GzipFile(fileobj=target, mode='wb') as output:
                        shutil.copyfileobj(source, output)
                os.utime(staged, (path.stat().st_mtime, path.stat().st_mtime))
                staged.replace(packed)
                path.unlink()
            finally:
                staged.unlink(missing_ok=True)
    archives = sorted((p for p in directory.iterdir() if ARCHIVE.fullmatch(p.name)
                       and not p.is_symlink()), key=lambda p: p.name, reverse=True)
    total = 0
    for path in archives:
        stat = path.stat()
        total += stat.st_size
        if stat.st_mtime < now - 90 * 86400 or total > 512 * 1024**2:
            # Never unlink a recently rotated file that a worker may still hold.
            if stat.st_mtime < now - 60:
                path.unlink()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    args = parser.parse_args()
    os.umask(0o077)
    with (args.directory / '.rotation.lock').open('a') as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        rotate(args.directory, time.time())


if __name__ == '__main__':
    main()

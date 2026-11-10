#!/usr/bin/env python3
"""Read experimental native source-counter profiles after execution ends.

Profiles contain the exact manifest plus shared, aligned 64-bit counters.
Forked processes share counters; each exec creates a separate profile. Mapped
counters survive abnormal exits. Counts are native-endian, identified in the
header; manifest lengths use little endian. Only identical manifests merge.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct


def read(path):
    raw = path.read_bytes()
    if len(raw) < 24 or raw[:7] != b"HNKCOV1" or raw[7] not in (1, 2):
        raise ValueError(f"{path}: invalid coverage header")
    count, size = struct.unpack_from("<QQ", raw, 8)
    offset = (24 + size + 7) & ~7
    if len(raw) != offset + count * 8:
        raise ValueError(f"{path}: incomplete coverage profile")
    manifest = raw[24:24 + size]
    decoded = json.loads(manifest)
    sites = decoded["sites"]
    if decoded["version"] != 1 or [s["id"] for s in sites] != list(range(count)):
        raise ValueError(f"{path}: invalid site inventory")
    counts = struct.unpack_from(("<" if raw[7] == 1 else ">") + f"{count}Q", raw, offset)
    if any(n and not s["emitted"] for s, n in zip(sites, counts)):
        raise ValueError(f"{path}: hits for an unemitted counter")
    return manifest, counts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profiles", nargs="+", type=Path)
    parser.add_argument("--prefix", default="")
    args = parser.parse_args()
    manifest, total = None, None
    seen = set()
    for path in args.profiles:
        stat = path.stat()
        identity = (stat.st_dev, stat.st_ino)
        if identity in seen:
            raise ValueError(f"duplicate profile: {path}")
        seen.add(identity)
        current, counts = read(path)
        if manifest is None:
            manifest, total = current, list(counts)
        elif manifest != current:
            raise ValueError("profiles from different source inventories cannot merge")
        else:
            total = [a + b for a, b in zip(total, counts)]
    data = json.loads(manifest)
    sites = [{**s, "hits": total[s["id"]]} for s in data["sites"] if s["file"].startswith(args.prefix)]
    print(json.dumps({
        "scope": "experimental source sites; inventory and preservation incomplete",
        "profiles": len(seen),
        "profile_paths": [str(p) for p in args.profiles],
        "manifest_sha256": hashlib.sha256(manifest).hexdigest(),
        "files": data.get("files", []),
        "sites": len(sites),
        "hit": sum(s["hits"] > 0 for s in sites),
        "missed": sum(s["emitted"] and s["hits"] == 0 for s in sites),
        "unmeasured": sum(not s["emitted"] for s in sites),
        "records": sites,
    }, indent=2))


if __name__ == "__main__":
    main()

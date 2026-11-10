#!/usr/bin/env python3
"""Read experimental native source-counter profiles after execution ends.

Profiles contain the exact manifest plus shared, aligned 64-bit counters.
Forked processes share counters; each exec creates a separate profile. Mapped
counters survive abnormal exits. Counts are native-endian, identified in the
header; manifest lengths use little endian. Only identical manifests merge.
"""
import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import re
import struct


KINDS = {"function", "statement", "true", "false", "match_arm",
         "rhs_entered", "rhs_skipped", "loop_entered", "loop_exhausted"}
ORIGINS = {"runtime", "ghost", "generated", "unknown"}


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate manifest property: {key}")
        result[key] = value
    return result


def validate_manifest(data, count):
    if not isinstance(data, dict) or type(data.get("version")) is not int or data["version"] != 1:
        raise ValueError("unsupported coverage manifest version")
    files, sites = data.get("files"), data.get("sites")
    if not isinstance(files, list) or not isinstance(sites, list) or len(sites) != count:
        raise ValueError("invalid source or site inventory")
    paths = set()
    for source in files:
        if not isinstance(source, dict) or not isinstance(source.get("path"), str) or not source["path"]:
            raise ValueError("invalid source path")
        if source["path"] in paths or not re.fullmatch(r"[0-9a-f]{16}", source.get("fnv1a64", "")):
            raise ValueError("duplicate source or invalid source fingerprint")
        paths.add(source["path"])
    locations = set()
    for index, site in enumerate(sites):
        if not isinstance(site, dict) or type(site.get("id")) is not int or site["id"] != index:
            raise ValueError("invalid site identifier")
        unknown_source = (site.get("origin") == "unknown" and isinstance(site.get("file"), str)
                          and re.fullmatch(r"<unknown-source:[0-9]+>", site["file"]))
        if (site.get("file") not in paths and not unknown_source) or site.get("kind") not in KINDS:
            raise ValueError("unknown site source or kind")
        if any(type(site.get(k)) is not int or site[k] < 0 for k in ("line", "column")):
            raise ValueError("invalid source coordinate")
        if type(site.get("emitted")) is not bool:
            raise ValueError("site emitted flag must be Boolean")
        if "origin" in site and site["origin"] not in ORIGINS:
            raise ValueError("unknown site origin")
        key = (site["file"], site["line"], site["column"], site["kind"])
        if key in locations:
            raise ValueError("duplicate source site")
        locations.add(key)


def read(path):
    raw = path.read_bytes()
    if len(raw) < 24 or raw[:7] != b"HNKCOV1" or raw[7] not in (1, 2):
        raise ValueError(f"{path}: invalid coverage header")
    count, size = struct.unpack_from("<QQ", raw, 8)
    offset = (24 + size + 7) & ~7
    if len(raw) != offset + count * 8:
        raise ValueError(f"{path}: incomplete coverage profile")
    manifest = raw[24:24 + size]
    decoded = json.loads(manifest, object_pairs_hook=unique_object)
    validate_manifest(decoded, count)
    sites = decoded["sites"]
    counts = struct.unpack_from(("<" if raw[7] == 1 else ">") + f"{count}Q", raw, offset)
    if any(n and not s["emitted"] for s, n in zip(sites, counts)):
        raise ValueError(f"{path}: hits for an unemitted counter")
    return manifest, counts


def fingerprint(path):
    value = 0xcbf29ce484222325
    for byte in path.read_bytes():
        value = ((value ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    return f"{value:016x}"


def summarize(sites):
    hits = sum(s["hits"] > 0 for s in sites)
    missed = sum(s["emitted"] and s["hits"] == 0 for s in sites)
    unmeasured = sum(not s["emitted"] for s in sites)
    return {"sites": len(sites), "hit": hits, "missed": missed, "unmeasured": unmeasured,
            "hit_fraction_inventory": hits / len(sites) if sites else None,
            "hit_fraction_emitted": hits / (hits + missed) if hits + missed else None}


def report(profiles, prefix="", source_root=None):
    if not profiles:
        raise ValueError("no coverage profiles")
    manifest, total = None, None
    seen = set()
    for path in profiles:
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
    source_checks = []
    if source_root is not None:
        for source in data["files"]:
            path = source_root / source["path"]
            if source["path"].startswith("<"):
                source_checks.append({"path": source["path"], "status": "generated source"})
            elif fingerprint(path) != source["fnv1a64"]:
                raise ValueError(f"source fingerprint changed: {path}")
            else:
                source_checks.append({"path": source["path"], "status": "matched"})
    sites = [{**s, "origin": s.get("origin", "legacy/unclassified"), "hits": total[s["id"]]}
             for s in data["sites"] if s["file"].startswith(prefix)]
    if prefix and not sites:
        raise ValueError(f"source prefix selected no sites: {prefix}")
    grouped = {name: defaultdict(list) for name in ("origin", "kind", "file")}
    for site in sites:
        for name, groups in grouped.items():
            groups[site[name]].append(site)
    return {
        "scope": "source-site inventory; runtime, ghost, generated and unknown origins are separate",
        "limitations": ["unemitted sites are unmeasured, not covered",
                        "source coordinates do not establish semantic correctness",
                        "acceptance and exploratory workloads must be reported separately",
                        "profiles must be collected after all contributing processes exit"],
        "profiles": len(seen),
        "profile_paths": [str(p) for p in profiles],
        "manifest_sha256": hashlib.sha256(manifest).hexdigest(),
        "files": data.get("files", []),
        "source_checks": source_checks,
        **summarize(sites),
        "by_origin": {key: summarize(group) for key, group in sorted(grouped["origin"].items())},
        "by_kind": {key: summarize(group) for key, group in sorted(grouped["kind"].items())},
        "by_file": {key: summarize(group) for key, group in sorted(grouped["file"].items())},
        "records": sites,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profiles", nargs="+", type=Path)
    parser.add_argument("--prefix", default="")
    parser.add_argument("--source-root", type=Path, help="verify on-disk sources against recorded fingerprints")
    args = parser.parse_args()
    try:
        print(json.dumps(report(args.profiles, args.prefix, args.source_root), indent=2))
    except (ValueError, OSError, KeyError, TypeError, struct.error) as error:
        parser.exit(1, f"coverage: {error}\n")


if __name__ == "__main__":
    main()

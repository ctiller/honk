#!/usr/bin/env python3
"""Fetch and build the pinned C oracles the ports' fuzzers check against.

    python3 -I ports/oracles.py [--dest DIR] [NAME ...]    (default: all)

Each source is downloaded, checked against its pinned SHA-256, and built
under DIR (default build/oracles, which git ignores). The script ends by
printing the environment that points the fuzzers at the pinned builds:
`extern "lib"` resolves through LD_LIBRARY_PATH and Process::run through
PATH, ahead of the host's copies.

glibc (the glob and time oracle) is the process's own C library and cannot
be swapped in-process; those fuzzers name the host's version in their output.
"""

import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import tarfile
import urllib.request

UCD = "https://www.unicode.org/Public/16.0.0/ucd/"

# name: (version, url, sha256, build steps, products to install as (built path, kind))
PINS = {
    "openssl": (
        "3.5.8",
        "https://github.com/openssl/openssl/releases/download/openssl-3.5.8/openssl-3.5.8.tar.gz",
        "a8f84a39918ec6415ce765d9b429d313ba97b8143169c172e734b9514464f5b2",
        [["./Configure", "shared", "no-tests", "no-docs"], ["make", "-j{jobs}", "build_libs"]],
        [("libcrypto.so.3", "lib"), ("libcrypto.so", "lib")],
    ),
    "xxhash": (
        "0.8.3",
        "https://github.com/Cyan4973/xxHash/archive/refs/tags/v0.8.3.tar.gz",
        "aae608dfe8213dfd05d909a57718ef82f30722c392344583d3f39050c7f29a80",
        [["make", "-j{jobs}", "libxxhash"]],
        [("libxxhash.so.0.8.3", "lib"), ("libxxhash.so.0", "lib"), ("libxxhash.so", "lib")],
    ),
    "utf8proc": (
        "2.10.0",
        "https://github.com/JuliaStrings/utf8proc/archive/refs/tags/v2.10.0.tar.gz",
        "6f4f1b639daa6dca9f80bc5db1233e9cbaa31a67790887106160b33ef743f136",
        [["make", "-j{jobs}", "libutf8proc.so"]],
        [("libutf8proc.so.3.1.0", "lib"), ("libutf8proc.so.3", "lib"), ("libutf8proc.so", "lib")],
    ),
    "diffutils": (
        "3.12",
        "https://ftp.gnu.org/gnu/diffutils/diffutils-3.12.tar.xz",
        "7c8b7f9fc8609141fdea9cece85249d308624391ff61dedaf528fcb337727dfd",
        [["./configure", "--disable-nls"], ["make", "-j{jobs}"]],
        [("src/diff", "bin")],
    ),
    "patch": (
        "2.8",
        "https://ftp.gnu.org/gnu/patch/patch-2.8.tar.xz",
        "f87cee69eec2b4fcbf60a396b030ad6aa3415f192aa5f7ee84cad5e11f7f5ae3",
        [["./configure"], ["make", "-j{jobs}"]],
        [("src/patch", "bin")],
    ),
}

# Unicode 16.0.0 data: ports/unicode/gen/gen_tables.py's inputs (their hashes
# are in the header of ports/unicode/tables.bin) and the conformance files.
UCD_FILES = {
    "UnicodeData.txt": "ff58e5823bd095166564a006e47d111130813dcf8bf234ef79fa51a870edb48f",
    "DerivedCoreProperties.txt": "39d35161f2954497f69e08bdb9e701493f476a3d30222de20028feda36c1dabd",
    "CompositionExclusions.txt": "89e83cf9cc8bef6c1f8bf77e42cf6f0341dfa42e66261f4dbe9b492e7a23c8ee",
    "CaseFolding.txt": "6f1f9c588eb4a5c718d9e8f93b782685e5c7fec872cf05e8e6878053599e09bb",
    "EastAsianWidth.txt": "43adc76c0686a42cb370764eb8cfe2b2a45b10b855e5572a2db4a0eecce15d5b",
    "auxiliary/GraphemeBreakProperty.txt": "c29360bd6f7132811d701d29069541e827eb44bfc4c8fbde8c370d6982689dc1",
    "emoji/emoji-data.txt": "f1365a5173eee18e1f98b240cdc492e84a25f1ce7e0c9d1094eb29c41a22696a",
    "NormalizationTest.txt": "d811971453e7075e1ad56fb1b301eece5aa80757b81f6156e74a1bfb3ae5ceb1",
    "auxiliary/GraphemeBreakTest.txt": "ee2b9354d270ac061b29f09662cafea06341d77e704b8cc6bd72aaeeda363cb5",
}


def fetch(url, sha, path):
    if not os.path.exists(path):
        print(f"fetch {url}", file=sys.stderr)
        with urllib.request.urlopen(url) as r, open(path + ".part", "wb") as f:
            shutil.copyfileobj(r, f)
        os.replace(path + ".part", path)
    with open(path, "rb") as f:
        got = hashlib.sha256(f.read()).hexdigest()
    if got != sha:
        os.remove(path)
        sys.exit(f"{url}: sha256 {got}, pinned {sha}")


def build(name, dest, jobs):
    ver, url, sha, steps, products = PINS[name]
    src = os.path.join(dest, "src", f"{name}-{ver}")
    stamp = os.path.join(src, ".honk-built")
    if not os.path.exists(stamp):
        archive = os.path.join(dest, "dl", os.path.basename(url))
        fetch(url, sha, archive)
        shutil.rmtree(src, ignore_errors=True)
        os.makedirs(src)
        with tarfile.open(archive) as t:
            top = t.getnames()[0].split("/")[0]
            for m in t.getmembers():
                m.name = m.name[len(top) + 1:] if m.name.startswith(top + "/") else m.name
            t.extractall(src, filter="data")
        log = os.path.join(src, ".honk-build.log")
        for step in steps:
            argv = [a.format(jobs=jobs) for a in step]
            print(f"{name}: {' '.join(argv)}", file=sys.stderr)
            with open(log, "a") as lf:
                r = subprocess.run(argv, cwd=src, stdout=lf, stderr=lf)
            if r.returncode != 0:
                with open(log) as lf:
                    sys.stderr.write("".join(lf.readlines()[-30:]))
                sys.exit(f"{name}: build step failed; log in {log}")
        open(stamp, "w").close()
    for rel, kind in products:
        out = os.path.join(dest, kind, os.path.basename(rel))
        if os.path.lexists(out):
            os.remove(out)
        built = os.path.join(src, rel)
        if os.path.islink(built):
            os.symlink(os.readlink(built), out)
        else:
            shutil.copy2(built, out)
    print(f"{name} {ver}: ok", file=sys.stderr)


def fetch_ucd(dest):
    d = os.path.join(dest, "ucd-16.0.0")
    os.makedirs(d, exist_ok=True)
    for rel, sha in UCD_FILES.items():
        fetch(UCD + rel, sha, os.path.join(d, os.path.basename(rel)))
    print(f"ucd 16.0.0: ok ({d})", file=sys.stderr)


def main():
    names = sorted(PINS) + ["ucd"]
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--dest", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "build", "oracles"))
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 1)
    ap.add_argument("names", nargs="*", choices=names + [[]], metavar="NAME", help=" ".join(names))
    a = ap.parse_args()
    dest = os.path.abspath(a.dest)
    for sub in ("dl", "src", "lib", "bin"):
        os.makedirs(os.path.join(dest, sub), exist_ok=True)
    for name in a.names or names:
        fetch_ucd(dest) if name == "ucd" else build(name, dest, a.jobs)
    lib, bin_ = os.path.join(dest, "lib"), os.path.join(dest, "bin")
    print(f'export LD_LIBRARY_PATH="{lib}${{LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}}" PATH="{bin_}:$PATH"')


if __name__ == "__main__":
    main()

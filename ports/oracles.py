#!/usr/bin/env python3
"""Fetch and build the pinned C oracles the ports' fuzzers check against.

    python3 -I ports/oracles.py [--dest DIR] [NAME ...]    (default: all)

Each source is downloaded, checked against its pinned SHA-256, and built
under DIR (default build/oracles, which git ignores). The script ends by
printing the environment that points the fuzzers at the pinned builds:
`extern "lib"` resolves through LD_LIBRARY_PATH and Process::run through
PATH, ahead of the host's copies.

A C library cannot be loaded beside the host's, so libc behaviour is checked
against musl out of process: `musl` builds musl and then compiles each
ports/<port>/oracle/<name>.c statically against it into bin/<name>, a program
the fuzzer feeds batches of cases on stdin.

`ordmap` fetches FreeBSD's sys/tree.h and builds fuzz/oracle/ordmap.c over it
into lib/libordmap.so, the ordered map stdlib's containers are fuzzed against.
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

# chimerautils' meson setup needs libxo and libacl for the whole tree even to
# build one target, so diff and patch are compiled directly with the project's
# flags. An empty config-compat.h declares every compat function.
BSD_CC = ["cc", "-std=c99", "-O2", "-Wno-unused-result", "-D_GNU_SOURCE", "-D_FILE_OFFSET_BITS=64",
          "-D_CHIMERAUTILS_BUILD", "-Dlint", "-Iinclude", "-Isrc.freebsd/include"]
BSD_COMPAT = ["src.freebsd/compat/strftime.c", "src.freebsd/compat/mktemp.c", "src.compat/strtonum.c",
              "src.compat/strlfuncs.c", "src.compat/err.c", "src.compat/reallocf.c"]
BSD_DIFF = "src.freebsd/diffutils/diff/"
BSD_PATCH = "src.freebsd/patch/"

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
    "zlib": (
        "1.4",
        "https://github.com/madler/zlib/releases/download/v1.4/zlib-1.4.tar.gz",
        "02dd159783677a749c04adbdd02b55b8a2bcc7e054f51b76b549199a916ad584",
        [["./configure"], ["make", "-j{jobs}", "libz.so.1.4"]],
        [("libz.so.1.4", "lib"), ("libz.so.1", "lib"), ("libz.so", "lib")],
    ),
    "musl": (
        "1.2.6",
        "https://musl.libc.org/releases/musl-1.2.6.tar.gz",
        "d585fd3b613c66151fc3249e8ed44f77020cb5e6c1e635a616d3f9f82460512a",
        [["./configure", "--prefix={src}/inst", "--disable-shared"], ["make", "-j{jobs}"], ["make", "install"]],
        [],
    ),
    # FreeBSD diff and patch, installed as bsddiff and bsdpatch.
    "chimerautils": (
        "15.1.2",
        "https://github.com/chimera-linux/chimerautils/archive/refs/tags/v15.1.2.tar.gz",
        "b03e279e0e291968852094ec2946329ac450c863eda909bed0b8a2e1baf884fe",
        [["touch", "include/config-compat.h"],
         BSD_CC + ["-o", "bsddiff"] + [BSD_DIFF + f for f in ("diff.c", "diffdir.c", "diffreg.c", "pr.c", "xmalloc.c")]
         + BSD_COMPAT + ["-lm"],
         BSD_CC + ["-o", "bsdpatch"] + [BSD_PATCH + f for f in ("patch.c", "backupfile.c", "inp.c", "mkpath.c", "pch.c", "util.c")]
         + BSD_COMPAT],
        [("bsddiff", "bin"), ("bsdpatch", "bin")],
    ),
}

# FreeBSD's red-black tree header, compiled with the flags FreeBSD builds it
# under: its parent-pointer bits alias, and GCC misreads one rotation.
TREE_H = ("14.3.0", "https://raw.githubusercontent.com/freebsd/freebsd-src/release/14.3.0/sys/sys/tree.h",
          "bf03fea3c344fec4aefdddb565578eac35bd016ee93a973f608031556acd0e7b")
ORDMAP_CC = ["cc", "-shared", "-fPIC", "-O2", "-std=c99", "-Wall", "-Wextra", "-Werror",
             "-fno-strict-aliasing", "-Wno-maybe-uninitialized"]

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
            argv = [a.format(jobs=jobs, src=src) for a in step]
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
    if name == "musl":
        musl_oracles(dest, os.path.join(src, "inst", "bin", "musl-gcc"), ver)
    print(f"{name} {ver}: ok", file=sys.stderr)


# Each program gets HONK_MUSL_VERSION, so a fuzzer can refuse a stale build.
def musl_oracles(dest, cc, ver):
    ports = os.path.dirname(os.path.abspath(__file__))
    for port in sorted(os.listdir(ports)):
        d = os.path.join(ports, port, "oracle")
        if not os.path.isdir(d):
            continue
        for c in sorted(f for f in os.listdir(d) if f.endswith(".c")):
            src, out = os.path.join(d, c), os.path.join(dest, "bin", c[:-2])
            # Rebuild only when stale, and swap in atomically: fuzzers may be running it.
            if os.path.exists(out) and os.path.getmtime(out) >= max(os.path.getmtime(src), os.path.getmtime(cc)):
                continue
            argv = [cc, "-static", "-O2", "-std=c99", "-pedantic", "-Wall", "-Wextra", "-Werror",
                    f'-DHONK_MUSL_VERSION="{ver}"', "-o", out + ".tmp", src]
            r = subprocess.run(argv)
            if r.returncode != 0:
                sys.exit(f"musl oracle {port}/oracle/{c} failed to compile")
            os.replace(out + ".tmp", out)
            print(f"musl oracle: bin/{c[:-2]}", file=sys.stderr)


def fetch_ucd(dest):
    d = os.path.join(dest, "ucd-16.0.0")
    os.makedirs(d, exist_ok=True)
    for rel, sha in UCD_FILES.items():
        fetch(UCD + rel, sha, os.path.join(d, os.path.basename(rel)))
    print(f"ucd 16.0.0: ok ({d})", file=sys.stderr)


def build_ordmap(dest):
    ver, url, sha = TREE_H
    inc = os.path.join(dest, "src", f"freebsd-tree-{ver}")
    os.makedirs(os.path.join(inc, "sys"), exist_ok=True)
    fetch(url, sha, os.path.join(inc, "sys", "tree.h"))
    src = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fuzz", "oracle", "ordmap.c")
    out = os.path.join(dest, "lib", "libordmap.so")
    if subprocess.run(ORDMAP_CC + ["-isystem", inc, "-o", out + ".tmp", src]).returncode != 0:
        sys.exit("ordmap: fuzz/oracle/ordmap.c failed to compile")
    os.replace(out + ".tmp", out)
    print(f"ordmap (FreeBSD {ver} sys/tree.h): ok", file=sys.stderr)


def main():
    names = sorted(PINS) + ["ordmap", "ucd"]
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--dest", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "build", "oracles"))
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 1)
    ap.add_argument("names", nargs="*", choices=names + [[]], metavar="NAME", help=" ".join(names))
    a = ap.parse_args()
    dest = os.path.abspath(a.dest)
    for sub in ("dl", "src", "lib", "bin"):
        os.makedirs(os.path.join(dest, sub), exist_ok=True)
    for name in a.names or names:
        if name == "ucd":
            fetch_ucd(dest)
        elif name == "ordmap":
            build_ordmap(dest)
        else:
            build(name, dest, a.jobs)
    lib, bin_ = os.path.join(dest, "lib"), os.path.join(dest, "bin")
    print(f'export LD_LIBRARY_PATH="{lib}${{LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}}" PATH="{bin_}:$PATH"')


if __name__ == "__main__":
    main()

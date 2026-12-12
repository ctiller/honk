#!/usr/bin/env python3
"""The generated C99 gate (docs/rules/review.md#gates): every runnable
acceptance case (`expect: "ok"`, not a tool case) is compiled by honkc to C
(`honkc build --trust=unverified <level> <case> -o x.c`: nothing builds
verified yet, tools 7.1) and run against its oracle (testing.md:
exit status, stdout, stderr lines, the negative oracles):

  --mode sanitize  the C and honkc's runtime unit, compiled by cc with
                   -std=c99 -pedantic -Wall -Wextra -Werror (the runtime's
                   own -Wno-infinite-recursion, language 7.8) plus
                   -fsanitize=address,undefined -fno-sanitize-recover=all;
                   any sanitizer report fails the case, whatever its oracle
  --mode jit       the C compiled in process by libtcc through honk0's JIT
                   (honk0::jit::run_jit, the GS_HOSTED_JIT runtime; the
                   example run_coverage_jit): the C in JIT form, i.e. with
                   GS_EMBEDDED_JIT and jit_c.h and without the runtime
                   version, as honk0's assemble_jit_c lays it out

Every case that fails to build, compile, link or match prints one FAIL line;
nothing is skipped. Runs get a sanitizer or JIT allowance of SLOW times the
case's timeout.

With --cache DIR a case that passes leaves a key there: the hash of its C
(in JIT form for jit), the runtime unit or JIT runner, the compiler and its
flags, the allowance and the case's path and frontmatter. A later case with
the same key passes without being compiled and run again (honkc still
builds its C); every input to its verdict is the same.

  cgate.py --honkc H --root R --mode sanitize|jit --level -O1 --out DIR
           [--jobs N] [--cache DIR] [cases...]
"""
import argparse, hashlib, json, os, re, shutil, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

TIMEOUTS = {"short": 5, "moderate": 30, "long": 120, "eternal": 3600}
SLOW = {"sanitize": 4, "jit": 2}
STRICT = ["-std=c99", "-pedantic", "-Wall", "-Wextra", "-Werror", "-Wno-infinite-recursion"]
SAN = ["-fsanitize=address,undefined", "-fno-sanitize-recover=all", "-fno-omit-frame-pointer"]
# A sanitizer's report (a UBSan diagnostic is `<file>:<line>:<col>: runtime
# error: ...`; the Honk runtime's own `honk runtime error:` is not one).
REPORT = re.compile(r"ERROR: (Address|Leak|Thread|Memory)Sanitizer|:\d+:\d+: runtime error: |UndefinedBehaviorSanitizer")


# ---- frontmatter (language 2.1, 2.2) ----

def parse_value(s, i):
    """(value, next index) of the literal at s[i]."""
    if s.startswith('"""', i):
        e = s.index('"""', i + 3)
        body = s[i + 3:e]
        if "\n" not in body:
            return body, e + 3
        first, rest = body.split("\n", 1)
        lines = rest.split("\n")
        indent = lines[-1]
        out = []
        for l in lines[:-1]:
            out.append(l[len(indent):] if l.startswith(indent) else "")
        return "\n".join(out), e + 3
    if s[i] == '"':
        # (a string is bytes: `\xNN` is one byte, language 2.2)
        out, j = bytearray(), i + 1
        esc = {"n": "\n", "t": "\t", "r": "\r", "0": "\0", "\\": "\\", '"': '"', "'": "'"}
        while s[j] != '"':
            if s[j] == "\\":
                if s[j + 1] == "x":
                    out.append(int(s[j + 2:j + 4], 16))
                    j += 4
                    continue
                out += esc[s[j + 1]].encode()
                j += 2
                continue
            out += s[j].encode()
            j += 1
        return out.decode(errors="replace"), j + 1
    if s[i] in "[{":
        close = "]" if s[i] == "[" else "}"
        items, j = [], i + 1
        while True:
            j = skip(s, j)
            if s[j] == close:
                return items, j + 1
            if close == "}":
                m = re.compile(r"\w+\s*:").match(s, j)
                j = skip(s, m.end())
            v, j = parse_value(s, j)
            items.append(v)
            j = skip(s, j)
            if s[j] == ",":
                j += 1
    m = re.compile(r"-?(0x[0-9a-fA-F_]+|0b[01_]+|[0-9_]+)|true|false").match(s, i)
    t = m.group(0)
    if t in ("true", "false"):
        return t == "true", m.end()
    return int(t.replace("_", ""), 0), m.end()


def skip(s, j):
    while j < len(s):
        if s[j] in " \t\r\n":
            j += 1
        elif s.startswith("//", j):
            j = s.find("\n", j) if "\n" in s[j:] else len(s)
        else:
            break
    return j


def frontmatter(text):
    if text.startswith("﻿"):
        text = text[1:]
    text = text.replace("\r\n", "\n")
    if not text.startswith("---\n"):
        return {}
    end = text.find("\n---\n", 3)
    s, fm, j = text[4:end + 1], {}, 0
    while True:
        j = skip(s, j)
        if j >= len(s):
            return fm
        m = re.compile(r"(\w+)\s*:\s*").match(s, j)
        v, j = parse_value(s, m.end())
        fm[m.group(1)] = v
        j = skip(s, j)
        if j < len(s) and s[j] == ",":
            j += 1


# ---- honkc's runtime unit (honkc/cg/runtime.honk object_source) ----

CHUNKS = {
    "runtime.h": [("header_defs", "RUNTIME_H_DEFS"), ("header_api", "RUNTIME_H_API")],
    "runtime_impl.h": [("impl_core", "RUNTIME_IMPL_CORE"), ("impl_io", "RUNTIME_IMPL_IO"),
                       ("impl_fmt", "RUNTIME_IMPL_FMT"), ("native", "RUNTIME_NATIVE"), ("catch", "RUNTIME_CATCH"),
                       ("exact", "RUNTIME_EXACT"), ("exact_real", "RUNTIME_EXACT_REAL")],
    "runtime_threads.h": [("threads", "RUNTIME_THREADS")],
    "runtime_ext.h": [("ext", "RUNTIME_EXT"), ("catch_ext", "RUNTIME_CATCH_EXT"), ("exact_ext", "RUNTIME_EXACT_EXT")],
    "runtime_os.h": [("os_core", "RUNTIME_OS_CORE"), ("os_net", "RUNTIME_OS_NET"),
                     ("os_process", "RUNTIME_OS_PROCESS")],
    "goose.h": [("c_headers", "GOOSE_H")],
    "jit_c.h": [("c_headers", "JIT_C_H")],
}


def file_text(root, name):
    parts = []
    for f, const in CHUNKS[name]:
        rs = (root / "crates/honk0/src/runtime" / f"{f}.rs").read_text(encoding="utf-8")
        head = f'pub const {const}: &str = r#####"'
        s = rs.index(head) + len(head)
        e = rs.index('"#####', s)
        parts.append(rs[s + 1 if rs[s] == "\n" else s:e])
    return "\n".join(parts)


def runtime_source(root):
    h = 14695981039346656037
    for name in ["runtime.h", "runtime_impl.h", "runtime_threads.h", "runtime_ext.h", "runtime_os.h",
                 "goose.h", "jit_c.h"]:
        for b in file_text(root, name).encode():
            h = ((h ^ b) * 1099511628211) & (2 ** 64 - 1)
    ver = f"{h >> 16:012x}"
    out = ["/* The Honk runtime, written by `honk0 --emit-runtime`. Do not edit. */\n\n",
           f"#define GS_SEPARATE_RUNTIME 1\n#define GS_RUNTIME_OBJECT 1\n#define GS_NEED_THREADS 1\n"
           f"#define GS_RUNTIME_VERSION {ver}\n\n"]
    for name in ["runtime.h", "runtime_impl.h", "runtime_threads.h", "runtime_ext.h", "runtime_os.h"]:
        out.append(f"/* ==== {name} ==== */\n{file_text(root, name)}\n")
    return "".join(out), ver


def jit_form(c, root):
    """honkc's C as honk0's assemble_jit_c lays out a JIT unit."""
    banner = "/* ==== runtime.h ==== */\n"
    at = c.index(banner)
    head = re.sub(r"(?m)^#define GS_RUNTIME_VERSION \w+\n", "", c[:at])
    jit = (f"#define GS_EMBEDDED_JIT 1\n/* ==== jit_c.h ==== */\n{file_text(root, 'jit_c.h')}\n"
           "void *gs_jit_tls_slot(int64_t k, size_t n);\n")
    return head + jit + jit_tls(c[at:]) + "\nvoid gs_jit_cleanup(void) { free(gs_stks); gs_stks = NULL; gs_nstks = 0; }\n"


TLS = re.compile(r"(?m)^((?:static |GS_PROGRAM_STATE )*)GS_TLS ([^;=(]*?)(\w+)((?:\[[^\]]*\])*);$")


def jit_tls(c):
    """The unit's thread-local variables, which libtcc's in-memory output
    cannot place, as per-thread slots of the hosted runtime
    (gs_jit_tls_slot, crates/honk0/build.rs), zeroed as static storage is.
    A thread-local with an initializer fails the unit (its line stays)."""
    slots = {}

    def slot(m):
        name = m.group(3)
        if name in slots:
            return ""
        slots[name] = len(slots)
        return (f"typedef {m.group(2)}gs_jt_{name}{m.group(4)};\n"
                f"#define {name} (*(gs_jt_{name} *)gs_jit_tls_slot({slots[name]}, sizeof(gs_jt_{name})))")
    return TLS.sub(slot, c)


# ---- the oracle (testing.md; honkc driver/stage_exec.honk verify_job_output) ----

def verify(fm, code, out, err):
    out, err = out.replace("\r\n", "\n"), err.replace("\r\n", "\n")
    if REPORT.search(err):
        return "sanitizer report:\n" + "\n".join(err.splitlines()[:12])
    want = fm.get("exit", 0)
    if code != want:
        return f"expected exit code {want}, got {code}\n--- stdout:\n{out[-600:]}\n--- stderr:\n{err[-600:]}"
    if "wrong_exit" in fm and code == fm["wrong_exit"]:
        return f"matched negative oracle wrong_exit {code}"
    for l in fm.get("stderr", "").split("\n"):
        if l.strip() and l.strip() not in err:
            return f"stderr missing expected substring {l.strip()!r}\n--- got stderr:\n{err[-600:]}"
    if "wrong_stderr" in fm:
        ls = [l.strip() for l in fm["wrong_stderr"].split("\n") if l.strip()]
        if ls and all(any(t in g for g in err.split("\n") if not g[:1].isspace()) for t in ls):
            return "matched negative oracle wrong_stderr"
    if "stdout" in fm and out != fm["stdout"]:
        return f"stdout mismatch\n--- got:\n{out[-600:]}\n--- want:\n{fm['stdout'][-600:]}"
    if "wrong_stdout" in fm and out == fm["wrong_stdout"]:
        return "matched negative oracle wrong_stdout"
    return None


def run(argv, cwd, secs, env=None):
    try:
        p = subprocess.run([str(x) for x in argv], cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                           capture_output=True, timeout=secs)
    except subprocess.TimeoutExpired:
        return None, "", ""
    code = p.returncode if p.returncode >= 0 else 1
    return code, p.stdout.decode(errors="replace"), p.stderr.decode(errors="replace")


def case(a, k, path, rt):
    root, fm = a.root, frontmatter(path.read_text(encoding="utf-8", errors="replace"))
    d = a.out / str(k)
    shutil.rmtree(d, ignore_errors=True)
    (d / "cwd").mkdir(parents=True)
    rel = path.relative_to(root)
    # (paths relative to the root, as the C records them: a key then holds
    # across checkouts)
    code, so, se = run([a.honkc, "build", "--trust=unverified", a.level, "--stdlib", "stdlib", rel, "-o", d / "prog.c"], root, 600)
    if code != 0:
        return f"{rel}: honkc build failed: " + ("timed out" if code is None else (so + se).strip()[-400:])
    c = (d / "prog.c").read_text(encoding="utf-8", errors="replace")
    secs = TIMEOUTS.get(fm.get("timeout", "short"), 5) * SLOW[a.mode]
    if a.mode == "jit":
        c = jit_form(c, root)
    key = None
    if a.cache:
        h = hashlib.sha256(json.dumps([a.mode, a.ident, secs, str(rel), fm], sort_keys=True, default=str).encode())
        h.update(c.encode(errors="replace"))
        key = a.cache / h.hexdigest()
        if key.exists():
            os.utime(key)
            shutil.rmtree(d, ignore_errors=True)
            return None
    if a.mode == "sanitize":
        code, so, se = run([a.cc, *STRICT, "-O1", "-pthread", *SAN, d / "prog.c", rt, "-o", d / "prog",
                            "-lm", "-ldl"], d, 900)
        if code != 0:
            return f"{rel}: C compile failed: " + ("timed out" if code is None else (so + se).strip()[-600:])
        env = dict(os.environ, ASAN_OPTIONS="detect_leaks=1", UBSAN_OPTIONS="print_stacktrace=1")
        code, so, se = run([d / "prog"], d / "cwd", secs, env)
    else:
        (d / "prog.jit.c").write_text(c, encoding="utf-8")
        code, so, se = run([a.jit, d / "prog.jit.c", path], d / "cwd", secs)
    if code is None:
        return f"{rel}: timed out after {secs} s"
    why = verify(fm, code, so, se)
    if why:
        return f"{rel}: {why}"
    if key:
        key.touch()
    shutil.rmtree(d, ignore_errors=True)
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--honkc", required=True)
    ap.add_argument("--root", default=str(Path(__file__).resolve().parents[2]))
    ap.add_argument("--mode", choices=["sanitize", "jit"], required=True)
    ap.add_argument("--level", default="-O1")
    ap.add_argument("--out", required=True)
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--cc", default="cc")
    ap.add_argument("--cache")
    ap.add_argument("cases", nargs="*")
    a = ap.parse_args()
    a.root, a.out = Path(a.root).resolve(), Path(a.out).resolve()
    a.honkc = Path(a.honkc).resolve()
    shutil.rmtree(a.out, ignore_errors=True)
    a.out.mkdir(parents=True)
    cases = [Path(c).resolve() for c in a.cases] or sorted((a.root / "tests").rglob("*.honk"))
    cases = [c for c in cases if frontmatter(c.read_text(encoding="utf-8", errors="replace")).get("expect") == "ok"]
    rt = None
    if a.mode == "sanitize":
        src, _ = runtime_source(a.root)
        (a.out / "runtime.c").write_text(src, encoding="utf-8")
        rt = a.out / "runtime.o"
        code, so, se = run([a.cc, *STRICT, "-O1", "-pthread", *SAN, "-c", a.out / "runtime.c", "-o", rt], a.out, 900)
        if code != 0:
            print(f"FAIL runtime: the runtime unit does not compile: {(so + se).strip()[-800:]}")
            return 1
    else:
        code, so, se = run(["cargo", "build", "--release", "-p", "honk0", "--example", "run_coverage_jit"],
                           a.root, 3600)
        a.jit = a.root / "target/release/examples/run_coverage_jit"
        if code != 0:
            print(f"FAIL jit: run_coverage_jit does not build: {(so + se).strip()[-800:]}")
            return 1
    # What besides a case's C decides its verdict (--cache).
    cc = subprocess.run([a.cc, "--version"], capture_output=True, text=True).stdout
    tool = (a.out / "runtime.c").read_bytes() if a.mode == "sanitize" else a.jit.read_bytes()
    a.ident = [cc, STRICT, SAN, hashlib.sha256(tool).hexdigest()]
    if a.cache:
        a.cache = Path(a.cache).resolve() / a.mode
        a.cache.mkdir(parents=True, exist_ok=True)
        old = time.time() - 30 * 86400   # keys unused for 30 days go
        for k in a.cache.iterdir():
            if k.stat().st_mtime < old:
                k.unlink(missing_ok=True)
    with ThreadPoolExecutor(a.jobs) as ex:
        got = list(ex.map(lambda kc: case(a, kc[0], kc[1], rt), enumerate(cases)))
    bad = [g for g in got if g]
    for g in bad:
        print("FAIL " + g.replace("\n", "\n    "))
    print(f"cgate: {a.mode} {a.level}: {len(cases)} cases, {len(cases) - len(bad)} passed, {len(bad)} failed")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

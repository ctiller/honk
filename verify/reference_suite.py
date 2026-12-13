#!/usr/bin/env python3
"""The acceptance suite's ok cases run by the reference runtime.

  verify/reference_suite.py --rt <honk-reference> [--honki-failing <file>]
                            [--jobs N] [--only <text>] [--list]

Each `expect: "ok"` case under tests/ is run as `honk-reference run <case>`
in a fresh, empty working directory with empty standard input, and judged
as docs/rules/testing.md says: its standard output against `stdout`, each
line of `stderr` somewhere in its standard error, its status against `exit`.
A reference run is honki's run with the platform as its host, so a case
`honki test` passes passes here, and a case honki leaves undefined for want
of a platform (Fs, Process) may pass too.

With --honki-failing, the output of `honki test --failing` (its shards'
outputs together), the cases honki does not fail but the reference runtime
does are listed: each is a defect of the runtime's driver or of this
script's reading of the case, and makes the exit status 1.
"""
import argparse
import concurrent.futures
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# A wall-clock bound for an interpreted run: honki bounds runs by fuel, and
# interprets a "short" case for up to minutes.
SECONDS = {"short": 900, "moderate": 1800, "long": 3600, "eternal": 14400}
ESCAPES = {"n": b"\n", "t": b"\t", "r": b"\r", "0": b"\0", "\\": b"\\", '"': b'"', "'": b"'"}


def unescape(text):
    """A string literal's bytes (language §2.2): its escapes, `\\xHH` a byte."""
    out = bytearray()
    i = 0
    while i < len(text):
        c = text[i]
        if c == "\\" and i + 1 < len(text):
            n = text[i + 1]
            if n == "x" and i + 3 < len(text):
                out.append(int(text[i + 2:i + 4], 16))
                i += 4
                continue
            out += ESCAPES.get(n, ("\\" + n).encode())
            i += 2
            continue
        out += c.encode()
        i += 1
    return bytes(out)


def frontmatter(text):
    """The case's frontmatter keys this script reads (texts as bytes), or
    None for no frontmatter."""
    if not text.startswith("---\n"):
        return None
    end = text.find("\n---", 4)
    if end < 0:
        return None
    body = text[4:end + 1]
    keys = {}
    for name in ("expect", "stdout", "stderr", "exit", "timeout", "command"):
        # A raw string: its lines less the closing delimiter's indentation.
        raw = re.search(r'^%s:[ \t]*"""\n(.*?)\n([ \t]*)"""' % name, body, re.S | re.M)
        if raw:
            pad = raw.group(2)
            keys[name] = "\n".join(l[len(pad):] if l.startswith(pad) else l.lstrip() for l in raw.group(1).split("\n")).encode()
            continue
        one = re.search(r'^%s:[ \t]*"((?:[^"\\\n]|\\.)*)"[ \t]*$' % name, body, re.M)
        if one:
            keys[name] = unescape(one.group(1))
            continue
        num = re.search(r"^%s:[ \t]*(-?\d+)[ \t]*$" % name, body, re.M)
        if num:
            keys[name] = int(num.group(1))
            continue
        if re.search(r"^%s:" % name, body, re.M):
            keys[name] = None   # a form this script does not read
    return keys


def cases():
    found = []
    for d, _, files in sorted(os.walk(os.path.join(ROOT, "tests"))):
        for f in sorted(files):
            if f.endswith(".honk"):
                path = os.path.join(d, f)
                keys = frontmatter(open(path, encoding="utf-8", errors="replace").read())
                if keys and keys.get("expect") == b"ok" and "command" not in keys:
                    found.append((os.path.relpath(path, ROOT), keys))
    return found


def judge(rt, rel, keys):
    """pass, fail, undefined, timeout or unread, and why."""
    if any(keys.get(k, 0) is None for k in ("stdout", "stderr", "exit")):
        return "unread", "an oracle in a form this script does not read"
    cwd = tempfile.mkdtemp(prefix="honk-refsuite-")
    seconds = SECONDS.get((keys.get("timeout") or b"").decode(), 900)
    try:
        p = subprocess.run([rt, "run", os.path.join(ROOT, rel), "--stdlib", os.path.join(ROOT, "stdlib")], cwd=cwd,
                           stdin=subprocess.DEVNULL, capture_output=True, timeout=seconds)
    except subprocess.TimeoutExpired:
        return "timeout", ""
    finally:
        shutil.rmtree(cwd, ignore_errors=True)
    out = p.stdout.replace(b"\r\n", b"\n")
    err = p.stderr.replace(b"\r\n", b"\n")
    if p.returncode == 2 and b"outside honki's scope" in err:
        return "outside", err.decode(errors="replace").strip().splitlines()[-1][:160]
    if p.returncode == 2 and (b"not defined by honki yet" in err or b"honki does not define this yet" in err):
        return "undefined", err.decode(errors="replace").strip().splitlines()[-1][:160]
    if "stdout" in keys and out != keys["stdout"]:
        return "fail", "stdout differs"
    for line in keys.get("stderr", b"").split(b"\n"):
        if line and line not in err:
            return "fail", f"stderr lacks: {line[:80]!r}"
    if p.returncode != keys.get("exit", 0):
        return "fail", f"exit {p.returncode}, not {keys.get('exit', 0)}"
    return "pass", ""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rt", required=True)
    ap.add_argument("--honki-failing")
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    ap.add_argument("--only", default="")
    ap.add_argument("--list", action="store_true", help="print every case that does not pass")
    a = ap.parse_args()
    rt = os.path.abspath(a.rt)
    todo = [c for c in cases() if a.only in c[0]]
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        results = list(pool.map(lambda c: (c[0],) + judge(rt, c[0], c[1]), todo))
    count = {}
    for _, verdict, _ in results:
        count[verdict] = count.get(verdict, 0) + 1
    print("reference_suite: " + ", ".join(f"{count.get(k, 0)} {k}" for k in ("pass", "fail", "undefined", "outside", "timeout", "unread"))
          + f" of {len(results)} ok cases")
    if a.list:
        for rel, verdict, why in results:
            if verdict != "pass":
                print(f"  {verdict}: {rel}: {why}")
    status = 0
    if a.honki_failing:
        text = open(a.honki_failing, encoding="utf-8", errors="replace").read()
        failing = set(re.findall(r"^(?:FAIL|FAILING):? +(\S+?)(?::|\s|$)", text, re.M))
        worse = [(rel, v, why) for rel, v, why in results if v in ("fail", "timeout", "undefined") and rel not in failing]
        gained = [rel for rel, v, _ in results if v == "pass" and rel in failing]
        print(f"reference_suite: {len(worse)} case(s) honki test does not fail fail here; {len(gained)} case(s) honki test "
              f"fails pass here")
        for rel, v, why in worse:
            print(f"  WORSE {v}: {rel}: {why}")
        for rel in gained:
            print(f"  GAINED: {rel}")
        if worse:
            status = 1
    return status


if __name__ == "__main__":
    sys.exit(main())

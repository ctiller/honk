#!/usr/bin/env python3
"""Metamorphic check of honki's verdicts: each
transform below rewrites every case under tests/ into a program the
specification judges alike, and any case whose `honki check` verdict
changes is printed. Exit status 1 when one does.

  reorder  top-level declarations in reverse order, imports, namespace
           and globals (initialized in declaration order, language §11.1)
           kept in place; compared as accepted, rejected or undefined,
           since the first error follows source order (tools §7.2)
  append   an uncalled declaration appended; same first line and status
  cycle    an uncalled 10-parameter rotating cycle appended, its names
           fresh (shadow tests reused ones); likewise
  guard    `guard c else { s3 } s2` as `if c { s2 } else { s3 }`, and
           `guard c; s2` as `if c { s2 }` (language §6.4); compared as
           reorder is, since the two forms' messages may differ
  unguard  the reverse: a block's last statement `if c { s2 }` as
           `guard c; s2`
  shadow   an uncalled function appended whose parameters, locals and
           nested functions reuse every top-level name (language §11.1)
  rename   every parameter name renamed throughout the file; same status
           and message, the names mapped back

A difference tests/baseline/metamorphic.txt lists (`<transform>: <case>
<finding>`) is known; the run fails on an unlisted one, on a listed one
that no longer differs, and on an entry whose finding is gone.

Subset fixture regression: --only append tests/errors/pkg_collision.honk

usage: metamorphic.py [--honki B] [--jobs N] [--only t1,t2] [--times F] [paths...]
(--times F: each check's seconds, read to order checks longest first and
written back)
Re-runs itself under build/cap.sh (else systemd-run) at 6G unless
HONK_CAPPED is set: every run on this host is capped.
"""
import json, os, re, shutil, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

R = Path(__file__).resolve().parents[2]
TOPKW = {"fn", "struct", "enum", "type", "let", "atomic", "import", "namespace",
         "capability", "handler", "proof", "program", "extern", "export", "pub",
         "spec", "verified", "tracked", "root", "property"}
CONTEXTUAL = {"result", "it", "self", "old", "forall", "exists", "use", "with", "excl", "append",
              "disjoint", "tracked", "effect", "capability", "handler", "proof", "spec", "by",
              "requires", "ensures", "decreases", "invariant", "program", "unwind", "resume",
              "become", "atomic", "root", "pub", "calc", "reveal", "hide", "stack", "from",
              "where", "super", "fields", "variants", "types", "int", "nat", "real", "build",
              "upto", "property", "verified", "discharge", "sorry", "fuzz", "runtime_check", "std"}
CYCLE = """
fn zz_rot(zz_a: const u8[:], zz_b: const u8[:], zz_c: const u8[:], zz_d: const u8[:], zz_e: const u8[:], zz_g: const u8[:], zz_h: const u8[:], zz_i: const u8[:], zz_j: const u8[:], zz_k: const u8[:], zz_n: i64) -> const u8[:] {
    if zz_n == 0 { return zz_a; }
    return zz_rot(zz_b, zz_c, zz_d, zz_e, zz_g, zz_h, zz_i, zz_j, zz_k, zz_a, zz_n - 1);
}
"""
CHAR = re.compile(r"'(\\.[^']*|[^\\'\n])'")
PLAIN = "\nfn zz_unused(n: i64) -> i64 { return n + 1; }\n"


def split_front(s):
    """(frontmatter, body): the frontmatter runs to its closing `---` line."""
    if not s.startswith("---\n"):
        return "", s
    i = s.find("\n---\n", 3)
    return ("", s) if i < 0 else (s[:i + 5], s[i + 5:])


def scan_info(s):
    """(code, closed): True where a byte is code, and whether comments/strings close."""
    code = [True] * len(s)
    closed = True
    i, n = 0, len(s)

    def string(i, f):   # from the opening quote; returns the index after
        nonlocal closed
        code[i] = False
        j = i + 1
        while j < n and s[j] != '"':
            if s[j] == "\\" or (f and s.startswith("{{", j)):
                code[j:j + 2] = [False] * len(code[j:j + 2])
                j += 2
                continue
            if f and s[j] == "{":
                j = hole(j + 1)
                continue
            code[j] = False
            j += 1
        if j < n:
            code[j] = False
        else:
            closed = False
        return j + 1

    def hole(j):   # inside an f-string's `{`; returns the index after its `}`
        nonlocal closed
        d = 1
        while j < n:
            c = s[j]
            if c == '"':
                j = string(j, s[j - 1:j] == "f")
                continue
            m = CHAR.match(s, j) if c == "'" else None
            if m:
                code[j:m.end()] = [False] * (m.end() - j)
                j = m.end()
                continue
            if c == "{":
                d += 1
            elif c == "}":
                d -= 1
                if d == 0:
                    return j + 1
            j += 1
        closed = False
        return j

    while i < n:
        c = s[i]
        if s.startswith("//", i):
            j = s.find("\n", i)
            j = n if j < 0 else j
        elif s.startswith("/*", i):
            d, j = 1, i + 2
            while j < n and d:
                if s.startswith("/*", j):
                    d, j = d + 1, j + 2
                elif s.startswith("*/", j):
                    d, j = d - 1, j + 2
                else:
                    j += 1
            if d:
                closed = False
        elif s.startswith('"""', i):
            k = s.find('"""', i + 3)
            if k < 0:
                closed = False
                j = n
            else:
                j = k + 3
        elif c == '"':
            f = i > 0 and s[i - 1] == "f" and not (i > 1 and (s[i - 2].isalnum() or s[i - 2] == "_"))
            i = string(i, f)
            continue
        elif c == "'":
            m = CHAR.match(s, i)
            if not m:
                i += 1
                continue
            j = m.end()
        else:
            i += 1
            continue
        for x in range(i, min(j, n)):
            code[x] = False
        i = j
    return code, closed


def scan(s):
    """A mask of s: True where a byte is code (not comment, string or char)."""
    return scan_info(s)[0]


def lines_with_depth(s, code):
    """[(line start offset, brace depth there)] over s."""
    out, d = [(0, 0)], 0
    for i, c in enumerate(s):
        if code[i] and c in "{([":
            d += 1
        elif code[i] and c in "})]":
            d -= 1
        elif c == "\n":
            out.append((i + 1, d))
    return out


def chunks(body):
    """The top-level declarations: [(first word, text)], after a prefix."""
    code = scan(body)
    starts = []
    for off, d in lines_with_depth(body, code):
        m = re.match(r"[a-z_]+", body[off:])
        if d == 0 and m and m.group(0) in TOPKW and code[off]:
            starts.append((off, m.group(0)))
    if not starts:
        return body, []
    pre = body[:starts[0][0]]
    out = []
    for k, (off, w) in enumerate(starts):
        end = starts[k + 1][0] if k + 1 < len(starts) else len(body)
        t = body[off:end]
        out.append((w, t if t.endswith("\n") else t + "\n"))
    return pre, out


def module_attr(body):
    return re.search(r"(?m)^verified(\([^)]*\))?\s*;", body) is not None


def t_reorder(src):
    front, body = split_front(src)
    if module_attr(body):
        return None
    pre, cs = chunks(body)
    pinned = {"import", "namespace", "let", "atomic"}
    mov = [t for w, t in cs if w not in pinned]
    if len(mov) < 2:
        return None
    mov.reverse()
    out = [t if w in pinned else mov.pop(0) for w, t in cs]
    return front + pre + "".join(out)


def finished_top(src):
    """Whether src ends at top level outside an unfinished comment, string or declaration."""
    if not src.endswith("\n"):
        return False
    _, body = split_front(src)
    if module_attr(body):
        return False
    code, closed = scan_info(body)
    if not closed or lines_with_depth(body, code)[-1][1] != 0:
        return False
    last = next((body[i] for i in range(len(body) - 1, -1, -1) if code[i] and not body[i].isspace()), "")
    return last in ("", ";", "}")


def appender(decl):
    def t(src):
        return src + decl if finished_top(src) else None
    return t


def block_end(s, code, i):
    """The index of the `}` closing the block open at i, or -1."""
    d = 0
    for j in range(i, len(s)):
        if code[j] and s[j] == "{":
            d += 1
        elif code[j] and s[j] == "}":
            d -= 1
            if d == 0:
                return j
    return -1


def stmt_end(s, code, i):
    """The end of the statement at i: past its `;` or its final `}`."""
    d = 0
    for j in range(i, len(s)):
        if not code[j]:
            continue
        if s[j] in "{([":
            d += 1
        elif s[j] in "})]":
            d -= 1
            if d < 0:
                return -1
        elif s[j] == ";" and d == 0:
            return j + 1
        elif s[j] == "\n" and d == 0 and s[i:j].rstrip().endswith("}"):
            return j
    return -1


def t_guard(src):
    """One guard per file, the first that is a whole line's statement."""
    front, body = split_front(src)
    code = scan(body)
    for m in re.finditer(r"(?m)^([ \t]*)guard (?!let )", body):
        i = m.start(0) + len(m.group(1))
        if not code[i]:
            continue
        e = stmt_end(body, code, i)
        if e < 0:
            continue
        stmt = body[i:e]
        # the rest of the enclosing block: up to the `}` that closes it
        d, j = 0, e
        while j < len(body):
            if code[j] and body[j] in "{([":
                d += 1
            elif code[j] and body[j] in "})]":
                if d == 0:
                    break
                d -= 1
            j += 1
        if j >= len(body) or body[j] != "}":
            continue
        rest = body[e:j]
        sc = scan(stmt)
        k = next((x for x in range(len(stmt)) if sc[x] and stmt.startswith(" else {", x)
                  and block_end(stmt, sc, x + 6) == len(stmt.rstrip()) - 1), -1)
        if k >= 0:
            cond, els = stmt[6:k], stmt[k + 1:].rstrip()
            new = f"if {cond} {{{rest}}} {els}"
        elif stmt.rstrip().endswith(";") and "{" not in stmt:
            new = f"if {stmt[6:].rstrip()[:-1]} {{{rest}}}"
        else:
            continue
        return front + body[:i] + new + "\n" + body[j:]
    return None


def t_unguard(src):
    """A block's last statement `if c { s2 }`, no else, as `guard c; s2`."""
    front, body = split_front(src)
    code = scan(body)
    for m in re.finditer(r"(?m)^([ \t]*)if (?!let )[^\n{]*\{[ \t]*\n", body):
        i = m.start(0) + len(m.group(1))
        if not code[i]:
            continue
        o = m.end(0) - 1
        while body[o] != "{":
            o -= 1
        c = block_end(body, code, o)
        if c < 0:
            continue
        after = body[c + 1:]
        if not re.match(r"[ \t]*\n[ \t]*\}", after):
            continue
        inner = body[o + 1:c]
        if not inner.strip() or not inner.rstrip().endswith((";", "}")):
            continue
        cond = body[i + 3:o].strip()
        return front + body[:i] + f"guard {cond};" + inner + body[c:c] + body[c + 1:]
    return None


def idents(s, code):
    for m in re.finditer(r"[A-Za-z_][A-Za-z0-9_]*", s):
        if code[m.start()] and s[m.end():m.end() + 1] != '"' and (m.start() == 0 or not (s[m.start() - 1].isalnum() or s[m.start() - 1] in "_'")):
            yield m


def t_shadow(src):
    if not finished_top(src):
        return None
    _, body = split_front(src)
    names = []
    for w, t in chunks(body)[1]:
        m = re.match(r"(?:pub\s+)?(?:spec\s+|export\s+(?:\"[^\"]*\"\s+)?)?(?:fn|let|atomic|struct|enum|type|tracked\s+struct|root\s+struct|program)\s+([A-Za-z_][A-Za-z0-9_]*)\b(?!::)", t)
        if m and m.group(1) not in names and m.group(1) not in CONTEXTUAL:
            names.append(m.group(1))
    if not names:
        return None
    ps = ", ".join(f"{n}: i64" for n in names)
    body2 = "".join(f"    {{ let {n} = 1; }}\n    {{ fn {n}() -> i64 {{ 0 }} }}\n" for n in names)
    return src + f"\nfn zz_shadow({ps}) -> i64 {{\n{body2}    return 0;\n}}\n"


TYPE_DECL = re.compile(r"\b(?:struct|enum|union)\s+([A-Za-z_][A-Za-z0-9_]*)")
ALIAS_DECL = re.compile(r"\btype\s+([A-Za-z_][A-Za-z0-9_]*)\s*=([^;]*);")
SIG_WORDS = re.compile(r"\b(requires|ensures|decreases|invariant|where|with)\b")
_STDLIB = []


def code_text(text):
    """text with comments, strings and chars blanked."""
    mask = scan(text)
    return "".join(c if mask[i] else " " for i, c in enumerate(text))


def type_names(body):
    """Names of types whose field names the rewrite cannot see declared: the struct, enum and
    union names of stdlib/**/*.honk, with the aliases of them, minus those the file declares
    itself (a struct declared in the file has its declaration, literals and patterns renamed
    together). Comments and strings are not read."""
    if not _STDLIB:
        decls, aliases = set(), []
        for f in sorted((R / "stdlib").rglob("*.honk")):
            t = code_text(f.read_text())
            decls.update(TYPE_DECL.findall(t))
            aliases.extend(ALIAS_DECL.findall(t))
        _STDLIB.append((decls, aliases))
    decls, aliases = _STDLIB[0]
    t = code_text(body)
    local = set(TYPE_DECL.findall(t))
    names = decls - local
    aliases = aliases + ALIAS_DECL.findall(t)
    for _ in range(3):      # an alias of an alias, in any order of declaration
        for n, rhs in aliases:
            if n not in local and set(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", rhs)) & names:
                names.add(n)
    return names, local


def chain_before(body, o):
    """The identifiers of the qualified type name (`a::T`, `E.V`, `T<..>.V`) before the `{` at o,
    and the index where that name starts."""
    names, k = [], o - 1
    while True:
        while k >= 0 and body[k].isspace():
            k -= 1
        if k >= 0 and body[k] == ">":
            d = 0
            while k >= 0:
                d += (body[k] == ">") - (body[k] == "<")
                k -= 1
                if d == 0:
                    break
            while k >= 0 and body[k].isspace():
                k -= 1
        e = k + 1
        while k >= 0 and (body[k].isalnum() or body[k] == "_"):
            k -= 1
        if k + 1 == e:
            return names, e
        names.append(body[k + 1:e])
        if k >= 0 and body[k] == ".":
            k -= 1
        elif k >= 1 and body[k - 1:k + 1] == "::":
            k -= 2
        else:
            return names, k + 1


def field_names(body, code):
    """Names in a field position in the brace body of a struct declaration, literal or pattern
    of a stdlib type (`{` after such a type name), or of an unknown type (such as a generic
    type parameter `T { s: s }`) not declared in the file. In a literal only `name: ..` entries
    are fields (a bare `name` is a positional expression); in a pattern (after let, var, is or
    for, before `=>`, `=` or in, or inside a pattern) a bare `name` is a field too. A `{` after
    anything else is a block and is not looked at."""
    types, local = type_names(body)
    pairs, stack = [], []
    for i, c in enumerate(body):
        if not code[i]:
            continue
        if c in "([{":
            stack.append((i, c))
        elif c in ")]}" and stack:
            o, oc = stack.pop()
            if oc in "{[":
                pairs.append((o, i, oc, stack[-1][0] if stack else -1))
    pairs.sort()
    pattern, names = set(), set()
    for o, i, oc, parent in pairs:
        if oc == "[":
            if (parent in pattern
                    or re.search(r"\b(let|var|is|for)\s*$", body[:o])
                    or re.match(r"\s*(=>|\.?=(?!=)|in\b)", body[i + 1:])):
                pattern.add(o)
            continue
        chain, st = chain_before(body, o)
        if not chain or set(chain) <= TOPKW | CONTEXTUAL:
            continue
        if parent >= 0 and body[parent] == "{" and re.search(r"\benum\s*$", body[:chain_before(body, parent)[1]]):
            continue    # a variant declared in a local enum
        if re.search(r"->[\w\s,.:<>&\[\]!]*$", body[:st]) and not SIG_WORDS.search(body[body.rindex("->", 0, st):st]):
            continue    # a fn signature's result types: this `{` opens the body
        pat = (parent in pattern
               or re.search(r"\b(let|var|is|for)\s*$", body[:st])
               or re.match(r"\s*(=>|\.?=(?!=)|in\b)", body[i + 1:]))
        if pat:
            pattern.add(o)
        if set(chain) & local:
            continue
        d, seg = 0, o + 1
        for j in range(o + 1, i + 1):
            if not code[j]:
                continue
            if body[j] in "([{":
                d += 1
            elif body[j] in ")]}" and j < i:
                d -= 1
            if (d == 0 and body[j] == ",") or j == i:
                fm = re.match(r"\s*([A-Za-z_][A-Za-z0-9_]*)\s*(:(?!:)|$)", body[seg:j])
                if fm and (pat or fm.group(2)):
                    names.add(fm.group(1))
                seg = j + 1
    return names


def t_rename(src):
    front, body = split_front(src)
    if re.search(r"(?m)^\s*import\s+(\.|\w+\s+from)", body):
        return None
    code = scan(body)
    params = set()
    for m in re.finditer(r"\bfn\s+[A-Za-z_:][A-Za-z0-9_:]*\s*(<[^(]*?>)?\s*\(", body):
        if not code[m.start()]:
            continue
        d, j, seg = 1, m.end(), m.end()
        while j < len(body) and d:
            if code[j] and body[j] in "([{<":
                d += body[j] != "<"
            elif code[j] and body[j] in ")]}":
                d -= 1
            if (d == 1 and code[j] and body[j] == ",") or d == 0:
                pm = re.match(r"\s*(?:var\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*:(?!:)", body[seg:j])
                if pm:
                    params.add(pm.group(1))
                seg = j + 1
            j += 1
    bad = set(CONTEXTUAL) | field_names(body, code)
    for m in idents(body, code):
        n, a, z = m.group(0), m.start(), m.end()
        if (a > 0 and body[a - 1] == ".") or body[z:z + 1] == "(" or body[z:z + 2] == "::" or (a > 1 and body[a - 2:a] == "::"):
            bad.add(n)
    ren = {n for n in params if n not in bad and not n.startswith("_")}
    if not ren:
        return None
    out, last = [], 0
    for m in idents(body, code):
        if m.group(0) in ren:
            out.append(body[last:m.end()] + "_zq")
            last = m.end()
    out.append(body[last:])
    return front + "".join(out)


TRANSFORMS = {"reorder": t_reorder, "append": appender(PLAIN), "cycle": appender(CYCLE),
              "guard": t_guard, "unguard": t_unguard, "shadow": t_shadow, "rename": t_rename}
# how a transform's verdict is compared: class only, message without
# position, or the whole first line
MODE = {"reorder": "class", "append": "line", "cycle": "line", "guard": "class",
        "unguard": "class", "shadow": "line", "rename": "msg"}


# An original's check gets BASE_LIMIT seconds; a rewrite of it gets
# max(MIN_LIMIT, SLOWDOWN x the original's time): a rewrite the spec calls
# equal takes comparable time, so one SLOWDOWN times slower still counts as a
# difference (reported as a timeout), while host load that slows the original
# slows the rewrite alike.
BASE_LIMIT, MIN_LIMIT, SLOWDOWN = 600, 300, 7
TIMES = {}   # checked file -> seconds its check took (None when it timed out)


def verdict(honki, f, root, limit=BASE_LIMIT):
    t0 = time.monotonic()
    try:
        p = subprocess.run([honki, "check", str(f), "--stdlib", str(R / "stdlib")], cwd=f.parent,
                           stdin=subprocess.DEVNULL, capture_output=True, timeout=limit, text=True,
                           errors="replace")
        rc, out = p.returncode, p.stdout + p.stderr
    except subprocess.TimeoutExpired:
        TIMES[f] = None
        return "timeout", ""
    TIMES[f] = time.monotonic() - t0
    lines = [l for l in out.splitlines() if ": warning: " not in l and l.strip()]
    first = lines[0] if lines else ""
    for parent in (f.parent, root, R):
        first = first.replace(str(parent) + os.sep, "").replace(parent.as_posix() + "/", "")
    first = first.replace(f.name, "<case>")
    return str(rc), first


def lim(c):
    return BASE_LIMIT if TIMES[c] is None else min(BASE_LIMIT, max(MIN_LIMIT, SLOWDOWN * TIMES[c]))


ATTEMPTS = {}   # rewrite file -> [(original s, limit s)] of each timed-out attempt


def judge(honki, t, c, f, root, base, first):
    """A rewrite's verdict, from first, its check run beside the original's
    and cut off at BASE_LIMIT. If the original timed out, it has no verdict.
    If the rewrite took longer than lim(c) (it would have been cut off
    there), load may have shifted since the original was timed: re-run the
    original, then the rewrite, back to back, and judge the retry against
    the fresh time; only a second timeout counts."""
    if TIMES[c] is None:
        return "timeout", ""
    if TIMES[f] is not None and TIMES[f] <= lim(c):
        return first
    ATTEMPTS[f] = [(TIMES[c], lim(c))]
    base[c] = verdict(honki, c, R)   # fresh time of the original, now under the current load
    if TIMES[c] is None:
        return "timeout", ""
    ATTEMPTS[f].append((TIMES[c], lim(c)))
    return verdict(honki, f, root, lim(c))


def same(mode, a, b):
    (ra, la), (rb, lb) = a, b
    if mode == "class":
        return ra == rb
    strip = lambda l: re.sub(r"^<case>:\d+:\d+: ", "", l).replace("_zq", "")
    if mode == "msg":
        return ra == rb and strip(la) == strip(lb)
    return a == b


KNOWN = R / "tests/baseline/metamorphic.txt"


def load_known():
    """The listed differences, {(transform, case)}, and how many entries
    are malformed or cite a finding that is gone."""
    known, bad = set(), 0
    for n, line in enumerate(KNOWN.read_text().splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        m = re.fullmatch(r"(\w+): (\S+) (docs/findings/\S+\.md)", line.strip())
        if not m or m.group(1) not in TRANSFORMS or not (R / m.group(2)).is_file() or not (R / m.group(3)).exists():
            print(f"{KNOWN.relative_to(R)}:{n}: bad entry (`<transform>: <case> <finding>`, the case and finding present): {line}")
            bad += 1
            continue
        if TRANSFORMS[m.group(1)]((R / m.group(2)).read_text(errors="replace")) is None:
            print(f"{KNOWN.relative_to(R)}:{n}: stale entry ({m.group(1)} does not rewrite {m.group(2)}): {line}")
            bad += 1
            continue
        known.add((m.group(1), m.group(2)))
    return known, bad


def main(argv):
    if not os.environ.get("HONK_CAPPED"):
        cap = R / "build/cap.sh"
        pre = [str(cap), "6G"] if cap.exists() else \
            ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=6G", "-p", "MemorySwapMax=0"]
        env = dict(os.environ, HONK_CAPPED="1")
        os.execvpe(pre[0], pre + ["timeout", "7200", sys.executable, __file__] + argv, env)
    honki, jobs, only, paths, times = str(R / "build/honki"), 8, list(TRANSFORMS), [], None
    i = 0
    while i < len(argv):
        if argv[i] in ("--honki", "--jobs", "--only", "--times"):
            v = argv[i + 1]
            if argv[i] == "--honki":
                honki = str(Path(v).resolve())
            elif argv[i] == "--jobs":
                jobs = int(v)
            elif argv[i] == "--times":
                times = Path(v).resolve()
            else:
                only = v.split(",")
            i += 2
        else:
            paths.append(Path(argv[i]).resolve())
            i += 1
    paths = paths or [R / "tests"]
    cases = sorted(c for p in paths for c in ([p] if p.is_file() else p.rglob("*.honk")))
    cases = [c for c in cases if not re.search(r'(?m)^expect:\s*"(helper|tool)"', c.read_text(errors="replace"))]
    tmp = Path(tempfile.mkdtemp())
    try:
        known, bad = load_known()
        work = []   # (transform, case, transformed path)
        selected_tops = {c.relative_to(R).parts[0] for c in cases if c.is_relative_to(R)}
        for t in only:
            (tmp / t).mkdir()
            # Relative imports and package sources need the full fixture tree.
            shutil.copytree(R / "tests", tmp / t / "tests")
            for e in R.iterdir():   # paths like ../../ports/x resolve as in R
                if e.name != "tests":
                    if e.name in selected_tops:
                        if e.is_dir():
                            shutil.copytree(e, tmp / t / e.name)
                        else:
                            shutil.copyfile(e, tmp / t / e.name)
                    else:
                        (tmp / t / e.name).symlink_to(e)
            for c in cases:
                in_repo = c.is_relative_to(R)
                new = TRANSFORMS[t](c.read_text(errors="replace"))
                if new is None:
                    continue
                rel_parent = c.relative_to(R).parent if in_repo else Path("_ext")
                d = tmp / t / rel_parent
                if not in_repo:
                    d.mkdir(parents=True, exist_ok=True)
                f = d / c.name
                f.write_text(new)
                work.append((t, c, f))
        # Every rewrite is written before any check runs; originals and
        # rewrites are then checked together, longest first by the times
        # --times holds (else by size), so a slow rewrite does not wait for
        # its original; each rewrite is judged once its original's time is
        # known (judge). The results keep the cases' order.
        name = lambda t, c: f"{t}:{c.relative_to(R).as_posix() if c.is_relative_to(R) else c}"
        items = [("orig", c, c) for c in cases] + work
        names = [name(t, c) for t, c, f in items]
        try:   # (two runs may share the file: a torn read is no times)
            prev = json.loads(times.read_text()) if times and times.exists() else {}
        except ValueError:
            prev = {}
        est = lambda i: prev.get(names[i]) or items[i][2].stat().st_size / 1e4
        order = sorted(range(len(items)), key=lambda i: -est(i))
        run = lambda i: verdict(honki, items[i][2], R if i < len(cases) else tmp / items[i][0])
        with ThreadPoolExecutor(jobs) as ex:
            first = dict(zip(order, ex.map(run, order)))
        if times:
            part = times.with_name(f"{times.name}.{os.getpid()}")
            part.write_text(json.dumps({names[i]: round(TIMES[items[i][2]], 2) for i in range(len(items))
                                        if TIMES[items[i][2]] is not None}, sort_keys=True))
            os.replace(part, times)
        base = {c: first[i] for i, c in enumerate(cases)}
        keep = []
        for j, (t, c, f) in enumerate(work):
            key = (t, c.relative_to(R).as_posix() if c.is_relative_to(R) else str(c))
            if t in ("append", "cycle", "shadow") and key not in known and base[c][0] != "0" and "'end of file'" in base[c][1]:
                continue
            keep.append((j, (t, c, f)))
        with ThreadPoolExecutor(jobs) as ex:
            got = list(ex.map(lambda jw: judge(honki, jw[1][0], jw[1][1], jw[1][2], tmp / jw[1][0], base,
                                                 first[len(cases) + jw[0]]), keep))
        work = [w for j, w in keep]
        diffs, listed, gone = 0, 0, 0
        counts = {t: 0 for t in only}
        for (t, c, f), v in zip(work, got):
            counts[t] += 1
            key = (t, c.relative_to(R).as_posix() if c.is_relative_to(R) else str(c))
            if same(MODE[t], base[c], v):
                if key in known:
                    gone += 1
                    print(f"LISTED BUT SAME {t} {key[1]} (remove it from {KNOWN.relative_to(R)})")
            elif key in known:
                listed += 1
            else:
                diffs += 1
                print(f"DIFF {t} {key[1]}\n  orig: rc={base[c][0]} {base[c][1]}\n  {t}: rc={v[0]} {v[1]}")
                if v[0] == "timeout" and f in ATTEMPTS:
                    print("  (" + "; ".join(f"attempt {n}: orig {o:.0f} s, {t} cut off at {l:.0f} s"
                                          for n, (o, l) in enumerate(ATTEMPTS[f], 1)) + ")")
        print(f"{len(cases)} cases; " + ", ".join(f"{t} {counts[t]}" for t in only)
              + f"; {diffs} differ unlisted, {listed} listed, {gone} listed but same, {bad} bad entries")
        return 1 if diffs or gone or bad else 0
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

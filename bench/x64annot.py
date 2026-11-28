#!/usr/bin/env python3
"""x64annot.py <exe> <annot> [<hist> <ops>] [--min N] [--func NAME]: honk-x64's
code with why each instruction is there.

<annot> is what `HONKC_X64_ANNOT=<annot> honkc run --backend x64` wrote
(be/x64/annot.honk): per function, the offsets from its entry at which an
MInst, an allocator edit, a prologue, an edge block or a stub starts. Each
instruction of <exe>'s disassembly gets the note it falls under. With an
icount histogram (bench/icount.c, run under `setarch -R`) and the number
of operations, each line shows its executions per operation, lines below
--min are left out, and a summary totals the executions per operation by
cause: per MOp for MInsts (with the IR operation they lower), and per kind
for allocator edits (move, spill store, reload, edge moves), prologues and
stubs."""
import re, subprocess, sys
from collections import defaultdict

args = [a for a in sys.argv[1:]]
mn = 0.0
only = None
if "--min" in args:
    k = args.index("--min"); mn = float(args[k + 1]); del args[k:k + 2]
if "--func" in args:
    k = args.index("--func"); only = args[k + 1]; del args[k:k + 2]
exe, annot = args[0], args[1]
hist = args[2] if len(args) > 2 else None
ops = float(args[3]) if len(args) > 3 else 1.0

notes = {}
cur = None
for line in open(annot):
    line = line.rstrip("\n")
    if line.startswith("## "):
        cur = line[3:]; notes[cur] = []; continue
    off, text = line.split("\t", 1)
    notes[cur].append((int(off), text))

cnt = {}
if hist:
    pie = "DYN" in subprocess.run(["readelf", "-h", exe], capture_output=True, text=True).stdout
    base = 0x555555554000 if pie else 0
    for line in open(hist):
        a, n = line.split(); cnt[int(a, 16) - base] = int(n)

def cause(text):
    if text.startswith("inst "):
        p = text.split()
        op = p[2]
        ir = ""
        if "<- " in text:
            rhs = text.split("<- ", 1)[1]
            m = re.search(r"=\s*([a-z_0-9.]+)", rhs) or re.match(r"\s*([a-z_0-9.]+)", rhs)
            ir = m.group(1) if m else ""
        return f"{op} ({ir})"
    if text.startswith("edge block"):
        return "edge block jump"
    for k in ("edge spill store", "edge reload", "edge move", "spill store", "reload", "move", "prologue", "stack check failure stub", "trap stub", "literal pool", "rename"):
        if text.startswith(k):
            return k
    return text.split()[0]

total = defaultdict(float)
fn = None
fstart = 0
out = []
for line in subprocess.run(["objdump", "-d", "--no-show-raw-insn", exe], capture_output=True, text=True).stdout.splitlines():
    m = re.match(r"([0-9a-f]+) <(.*)>:", line)
    if m:
        fn = m.group(2); fstart = int(m.group(1), 16)
        if fn in notes and (only is None or only == fn):
            out.append(f"\n{line}")
        continue
    m = re.match(r"\s*([0-9a-f]+):\s*(.*)", line)
    if not m or fn not in notes or (only is not None and only != fn):
        continue
    a = int(m.group(1), 16)
    off = a - fstart
    note = "(before the first note)"
    for o, t in notes[fn]:
        if o <= off:
            note = t
        else:
            break
    if m.group(2).startswith("nop") or m.group(2).startswith("xchg   %ax,%ax"):
        note = "alignment padding"
    c = cnt.get(a, 0) / ops
    if c > 0:
        total[cause(note) if note != "alignment padding" else "alignment padding"] += c
    if not hist or c >= mn:
        out.append(f"{c:8.2f}  {m.group(1)}: {m.group(2):40}  ; {note}" if hist else f"  {m.group(1)}: {m.group(2):40}  ; {note}")
print("\n".join(out))
if hist:
    print("\n== executions per operation by cause")
    for k, v in sorted(total.items(), key=lambda kv: -kv[1]):
        if v >= 0.005:
            print(f"{v:8.2f}  {k}")
    print(f"{sum(total.values()):8.2f}  total (annotated functions)")

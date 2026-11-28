#!/usr/bin/env python3
"""icount_kinds.py <exe> <hist> <ops>: from bench/icount's histogram of <exe>
(run under setarch -R), instructions per operation executed in <exe>'s own
text, and of them: stack stores and loads (mov to or from (%rbp)/(%rsp)) and
register-to-register movs. Instructions outside <exe> (ld.so, libc) are
reported separately."""
import re, subprocess, sys

exe, hist, ops = sys.argv[1], sys.argv[2], int(sys.argv[3])
pie = "DYN" in subprocess.run(["readelf", "-h", exe], capture_output=True, text=True).stdout
base = 0x555555554000 if pie else 0
cnt, total = {}, 0
for line in open(hist):
    a, n = line.split()
    cnt[int(a, 16) - base] = int(n)
    total += int(n)
inside = st = ld = mv = 0
for line in subprocess.run(["objdump", "-d", "--no-show-raw-insn", exe], capture_output=True, text=True).stdout.splitlines():
    m = re.match(r"\s*([0-9a-f]+):\s*(\S+)\s*(.*)", line)
    if not m:
        continue
    c = cnt.get(int(m.group(1), 16), 0)
    if not c:
        continue
    inside += c
    op, args = m.group(2), m.group(3)
    if op.startswith("mov") and ("(%rbp)" in args or "(%rsp)" in args):
        if args.endswith("(%rbp)") or args.endswith("(%rsp)"):
            st += c
        else:
            ld += c
    elif op == "mov" and re.fullmatch(r"%\w+,%\w+", args):
        mv += c
print(f"per op: {inside/ops:.1f} in exe ({(total-inside)/ops:.1f} outside); "
      f"stack stores {st/ops:.1f}, stack loads {ld/ops:.1f}, reg moves {mv/ops:.1f}")

#!/bin/bash
# Second oracle for the a64 encoders: runs honkc/be/a64/test.honk with a
# listing of every single-word encoding (`<hex word> <assembly>`), assembles
# the assembly column with llvm-mc and compares each encoding with the
# word honk's encoder produced. Skips (exit 0) without llvm-mc.
# usage (from the repository root): honkc/be/testdata/a64/llvm_check.sh [honk0]
set -e
MC=$(command -v llvm-mc-20 || command -v llvm-mc || true)
if [ -z "$MC" ]; then echo "llvm_check: no llvm-mc; skipped"; exit 0; fi
HONK0=${1:-target/release/honk0}
D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
build/cap.sh 6G timeout 600 "$HONK0" run honkc/be/a64/test.honk -- "$D/listing" </dev/null >/dev/null 2>&1 || true
[ -s "$D/listing" ] || { echo "llvm_check: the test wrote no listing"; exit 1; }
cut -d' ' -f2- "$D/listing" > "$D/asm.s"
"$MC" -triple=aarch64 -mattr=+fp-armv8 -show-encoding "$D/asm.s" > "$D/mc.out"
grep -o 'encoding: \[[^]]*\]' "$D/mc.out" \
  | sed 's/encoding: \[0x\(..\),0x\(..\),0x\(..\),0x\(..\)\]/\4\3\2\1/' > "$D/llvm"
cut -d' ' -f1 "$D/listing" > "$D/ours"
n=$(wc -l < "$D/ours")
if [ "$(wc -l < "$D/llvm")" != "$n" ]; then echo "llvm_check: llvm-mc gave $(wc -l < "$D/llvm") encodings for $n lines"; exit 1; fi
bad=$(paste -d' ' "$D/ours" "$D/llvm" "$D/asm.s" | awk '$1 != $2 { print "MISMATCH " $0; c++ } END { print c + 0 > "/dev/stderr" }' 2>"$D/count")
[ -n "$bad" ] && echo "$bad"
echo "llvm_check: $n encodings, $(cat "$D/count") differ from llvm-mc"
[ "$(cat "$D/count")" = 0 ]

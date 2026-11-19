#!/bin/bash
# Gate for honki's fuzz evidence (proofs §4.4, §4.5): `honkc check` does not
# sample a `fuzz()` discharge, so this generates the fuzz program for every
# demand honki's package reaches, builds it with --admit, and runs each
# fuzzer on SAMPLES samples (100000 by default: 1000 misses mutants of the
# image codec). Any FAIL fails the gate.
#   usage: honki/tools/fuzz_gate.sh [samples] [seed]
#   env:   HONKC (default build/honkc), STDLIB (default stdlib/)
# Every step runs under a memory cap with no swap (docs/rules/README.md).
set -eu
R=$(cd "$(dirname "$0")/../.." && pwd)
HONKC=${HONKC:-$R/build/honkc}
STDLIB=${STDLIB:-$R/stdlib}
SAMPLES=${1:-100000}
SEED=${2:-1}
cap() {   # cap <max> cmd...: build/cap.sh where the host has one
    local m=$1; shift
    if [ -x "$R/build/cap.sh" ]; then "$R/build/cap.sh" "$m" "$@" < /dev/null
    else systemd-run --user --scope -q -p MemoryMax="$m" -p MemorySwapMax=0 "$@" < /dev/null; fi
}
T=$(mktemp -d)
# The program imports honki's files by relative path, so it lives in honki/.
SRC=fuzz_main_$$.honk
trap 'rm -rf "$T" "$R/honki/$SRC"' EXIT
cd "$R/honki"
cap 4G timeout 300 "$HONKC" generate-fuzzers honki.honk -o "$SRC" --stdlib "$STDLIB"
cap 12G timeout 1800 "$HONKC" build --admit "$SRC" -o "$T/fuzz" --stdlib "$STDLIB" 2>&1 | grep -v ': warning: ' || true
[ -x "$T/fuzz" ] || { echo "fuzz_gate: the fuzz program did not build" >&2; exit 1; }
cap 4G timeout 900 "$T/fuzz" all "$SAMPLES" "$SEED"

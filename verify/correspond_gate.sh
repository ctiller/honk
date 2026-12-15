#!/bin/bash
# Gate for the fuzz evidence of verify/demand/correspond.honk (honkc
# interprets every program as honki does, targets §5.3): `honkc check` does
# not sample a `fuzz()` discharge, so this generates the fuzz program for
# the demands verify/correspond_evidence.honk discharges, builds it with
# --admit, and runs each fuzzer (lowers, optimizes, emits, corresponds and
# their _observed forms) on SAMPLES generated programs. Any FAIL fails the
# gate. The fuzz program is generated afresh each time, not committed.
#   usage: verify/correspond_gate.sh [samples] [seed]
#   env:   HONKC (default build/honkc), STDLIB (default stdlib/)
# Every step runs under a memory cap with no swap.
set -eu
R=$(cd "$(dirname "$0")/.." && pwd)
HONKC=${HONKC:-$R/build/honkc}
STDLIB=${STDLIB:-$R/stdlib}
SAMPLES=${1:-200}
SEED=${2:-1}
cap() {   # cap <max> cmd...: build/cap.sh where the host has one
    local m=$1; shift
    if [ -x "$R/build/cap.sh" ]; then "$R/build/cap.sh" "$m" "$@" < /dev/null
    else systemd-run --user --scope -q -p MemoryMax="$m" -p MemorySwapMax=0 "$@" < /dev/null; fi
}
T=$(mktemp -d)
# The program imports the evidence's files by relative path, so it lives in verify/.
SRC=fuzz_corr_$$.honk
trap 'rm -rf "$T" "$R/verify/$SRC"' EXIT
cd "$R/verify"
cap 4G timeout 300 "$HONKC" generate-fuzzers correspond_evidence.honk -o "$SRC" --stdlib "$STDLIB"
cap 13G timeout 1800 "$HONKC" build --admit --trust=unverified -O0 "$SRC" -o "$T/fuzz" --stdlib "$STDLIB" 2>&1 | grep -v ': warning: ' || true
[ -x "$T/fuzz" ] || { echo "correspond_gate: the fuzz program did not build" >&2; exit 1; }
cap 8G timeout 3600 "$T/fuzz" all "$SAMPLES" "$SEED"

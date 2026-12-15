#!/bin/bash
# Gate for the fuzz evidence of verify/demand/correspond.honk (honkc
# interprets every program as honki does, targets §5.3). `honkc check` does
# not sample a `fuzz()` discharge, so this generates the fuzz program for
# the demands verify/correspond_evidence.honk discharges, verify/fuzz_corr.honk
# (afresh each time, not committed), builds it with --admit, and:
#   * runs the harness's self-test (verify/correspond_mutants.honk): runs
#     that differ must break the observed proofs, runs that do not must not;
#   * runs each observed proof on SAMPLES generated programs: each must pass;
#   * runs each full proof, which compares memory images the compiled runs
#     do not show yet: each must FAIL, and at its first sample. One that
#     passes fails the gate, to be moved to the proofs that must pass.
#   usage: verify/correspond_gate.sh [samples] [seed]
#   env:   HONKC (default build/honkc), STDLIB (default stdlib/)
# Every step runs under a memory cap with no swap. Its last line is
# `correspond_gate: ok` or `correspond_gate: FAIL` and what failed.
set -eu
R=$(cd "$(dirname "$0")/.." && pwd)
HONKC=${HONKC:-$R/build/honkc}
STDLIB=${STDLIB:-$R/stdlib}
SAMPLES=${1:-200}
SEED=${2:-1}
MUST_PASS="lowers_observed optimizes_observed emits_observed corresponds_observed"
EXPECTED_FAIL="lowers optimizes emits corresponds"   # no compiled run shows its memory yet
cap() {   # cap <max> cmd...: build/cap.sh where the host has one
    local m=$1; shift
    if [ -x "$R/build/cap.sh" ]; then "$R/build/cap.sh" "$m" "$@" < /dev/null
    else systemd-run --user --scope -q -p MemoryMax="$m" -p MemorySwapMax=0 "$@" < /dev/null; fi
}
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
cd "$R/verify"
cap 4G timeout 300 "$HONKC" generate-fuzzers correspond_evidence.honk -o fuzz_corr.honk --stdlib "$STDLIB"
for p in fuzz_corr correspond_mutants; do
    cap 6G timeout 1800 "$HONKC" build --admit --trust=unverified -O0 $p.honk -o "$T/$p" --stdlib "$STDLIB" 2>&1 | grep -v ': warning: ' || true
    [ -x "$T/$p" ] || { echo "correspond_gate: FAIL: $p.honk did not build" >&2; exit 1; }
done
bad=""
cap 8G timeout 1800 "$T/correspond_mutants" || bad="$bad the-self-test"
for p in $MUST_PASS; do
    cap 8G timeout 3600 "$T/fuzz_corr" "corr::$p" "$SAMPLES" "$SEED" || bad="$bad $p"
done
for p in $EXPECTED_FAIL; do
    rc=0
    out=$(cap 8G timeout 3600 "$T/fuzz_corr" "corr::$p" "$SAMPLES" "$SEED" 2>&1) || rc=$?
    if [ $rc -eq 1 ] && [[ $out == "corr::$p: FAIL at sample 0"* ]]; then echo "corr::$p: fails, as expected"
    else echo "corr::$p: rc $rc, not the failure expected: ${out:0:300}"; bad="$bad $p(unexpected)"; fi
done
if [ -n "$bad" ]; then echo "correspond_gate: FAIL:$bad"; exit 1; fi
echo "correspond_gate: ok"

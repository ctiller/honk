#!/bin/bash
# Gate for the fuzz evidence of verify/demand/correspond.honk (honkc
# interprets every program as honki does, targets §5.3). `honkc check` does
# not sample a `fuzz()` discharge, so this generates the fuzz program for
# the demands verify/correspond_evidence.honk discharges, verify/fuzz_corr.honk
# (afresh each time, not committed), builds it with --admit, and:
#   * runs the harness's self-test (verify/correspond_mutants.honk): runs
#     that differ must break the observed proofs, runs that do not must not,
#     and memory compared a window at a time shows what differs;
#   * runs the C backend's self-test (verify/correspond_c_test.honk): the
#     same for honkc's C backend (correspond_c.honk), whose runs $HONKC
#     builds with the harness standing in for its C compiler, compared on
#     what they observe (not memory); an atomic its map of globals does not
#     account for is no result, and a failure a region took does not stand
#     for a later end of the run;
#   * runs the programs of verify/correspond_memory.txt on both sides and
#     compares their memory (verify/correspond_memory.sh), printing how many
#     were fully, partly and not compared: fewer fully compared than
#     verify/correspond_memory.full records fails the gate (0 while the
#     compiled runs show no memory: correspond_evidence.honk's gaps);
#   * runs each observed proof (the _observed_made lemmas of
#     correspond_evidence.honk) on as many generated programs as hold FULL
#     whole runs, ones honki runs to their end (verify/correspond_ends.honk
#     counts them, and prints the rest by their ends: a program out of
#     honki's fuel or past a hole is compared until there, and one whose
#     requires is violated not at all, as targets §5.3 owes nothing for
#     it); each proof must pass, on the
#     samples counted: each prints the text of every sample it checks, and
#     all must be the texts counted. These cover how a program ends, its
#     code, its output and what it asks at its sync points, in their order,
#     and not its memory;
#   * runs each full proof (the _made lemmas), which compares memory
#     images the compiled runs do not show yet: each must FAIL, and at its
#     first sample. One that
#     passes fails the gate, to be moved to the proofs that must pass.
#   usage: verify/correspond_gate.sh [full] [seed]
#   env:   HONKC (default build/honkc), STDLIB (default stdlib/)
# Every step runs under a memory cap with no swap. Its last line is
# `correspond_gate: ok (...)` or `correspond_gate: FAIL` and what failed.
set -eu
R=$(cd "$(dirname "$0")/.." && pwd)
HONKC=${HONKC:-$R/build/honkc}
STDLIB=${STDLIB:-$R/stdlib}
FULL=${1:-200}
SEED=${2:-1}
# (the demand's proofs take what is fuzzed from these lemmas and assume the
# rest, the gaps correspond_evidence.honk lists)
MUST_PASS="lowers_observed_made optimizes_observed_made emits_observed_made corresponds_observed_made"
EXPECTED_FAIL="lowers_made optimizes_made emits_made corresponds_made"   # no compiled run shows its memory yet
cap() {   # cap <max> cmd...: build/cap.sh where the host has one
    local m=$1; shift
    if [ -x "$R/build/cap.sh" ]; then "$R/build/cap.sh" "$m" "$@" < /dev/null
    else systemd-run --user --scope -q -p MemoryMax="$m" -p MemorySwapMax=0 "$@" < /dev/null; fi
}
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
cd "$R/verify"
cap 4G timeout 300 "$HONKC" generate-fuzzers correspond_evidence.honk -o fuzz_corr.honk --stdlib "$STDLIB"
# (each fuzzer prints a valid sample's text just before it checks it)
sed -i 's/^        let ok = fz_catch(why) { fz_body_/        say_sample(s, g0);\n&/' fuzz_corr.honk
[ "$(grep -c '^        say_sample(s, g0);$' fuzz_corr.honk)" = "$(grep -c '^fn corr::fz_body_' fuzz_corr.honk)" ] || { echo "correspond_gate: FAIL: the generated fuzzers' text is not what this edits" >&2; exit 1; }
cat >> fuzz_corr.honk << 'E'

fn corr::say_sample(s: i64, k: const corr::Case&) {
    var t: u8[>..] = [];
    format(t, f"sample {s} = ");
    for f in k.sources.files {
        fuzzrt::show_bytes(t, f.text);
        break;
    }
    print(t);
}
E
for p in fuzz_corr correspond_mutants correspond_c_test correspond_smoke correspond_memory correspond_ends; do
    cap 8G timeout 1800 "$HONKC" build --admit --trust=unverified -O0 $p.honk -o "$T/$p" --stdlib "$STDLIB" 2>&1 | grep -v ': warning: ' || true
    [ -x "$T/$p" ] || { echo "correspond_gate: FAIL: $p.honk did not build" >&2; exit 1; }
done
bad=""
cap 8G timeout 1800 "$T/correspond_mutants" || bad="$bad the-self-test"
(cd "$R" && cap 3G timeout 1800 "$T/correspond_c_test" --honkc "$HONKC" --stdlib "$STDLIB") || bad="$bad the-C-self-test"
(cd "$R" && cap 8G timeout 3600 verify/correspond_memory.sh "$T/correspond_smoke" "$T/correspond_memory" verify/correspond_memory.txt verify/correspond_memory.full) || bad="$bad memory"
echo "The observed proofs, next: how each program ends, its code, its output and its sync points in order. They do not compare memory."
cap 8G timeout 3600 "$T/correspond_ends" --full "$FULL" "$SEED" > "$T/ends" || { echo "correspond_gate: FAIL: $(tail -n 1 "$T/ends"): not $FULL whole runs" >&2; exit 1; }
ends=$(grep '^corr_ends: ' "$T/ends")
grep '^sample ' "$T/ends" > "$T/texts"
read -r SAMPLES VALID <<< "$(sed -E 's/^corr_ends: samples=([0-9]+) valid=([0-9]+) .*/\1 \2/' <<< "$ends")"
echo "Each proof's samples: $ends"
for p in $MUST_PASS; do
    rc=0
    cap 8G timeout 3600 "$T/fuzz_corr" "corr::$p" "$SAMPLES" "$SEED" > "$T/out" 2>&1 || rc=$?
    grep -v '^sample ' "$T/out" || true
    if [ $rc -ne 0 ]; then bad="$bad $p"
    elif [ "$(grep -v '^sample ' "$T/out")" != "corr::$p: ok: $VALID valid of $SAMPLES samples" ]; then bad="$bad $p(other-samples-than-counted)"
    elif ! grep '^sample ' "$T/out" | cmp -s - "$T/texts"; then bad="$bad $p(other-texts-than-counted)"
    else echo "corr::$p: the text of each of its $VALID samples is the one counted"; fi
done
for p in $EXPECTED_FAIL; do
    rc=0
    cap 8G timeout 3600 "$T/fuzz_corr" "corr::$p" "$SAMPLES" "$SEED" > "$T/out" 2>&1 || rc=$?
    if [ $rc -eq 1 ] && grep -q "^corr::$p: FAIL at sample 0" "$T/out" && [ "$(grep '^sample ' "$T/out")" = "$(head -n 1 "$T/texts")" ]; then echo "corr::$p: fails, as expected"
    else echo "corr::$p: rc $rc, not the failure expected: $(grep -v '^sample ' "$T/out" | head -c 300)"; bad="$bad $p(unexpected)"; fi
done
if [ -n "$bad" ]; then echo "correspond_gate: FAIL:$bad"; exit 1; fi
echo "correspond_gate: ok ($FULL whole runs for each observed proof: outcomes, output and the sequence of sync points; of memory, only what the memory line above counts as compared)"

#!/bin/bash
# Proof by evaluation's checks (proof/proof_eval.honk): each case here is
# checked with `<honkc> check` and listed with `<honkc> obligations`; every
# `// expect: <text>` line must appear in that output, and the check's exit
# status must be the `// status:` line's. Each case is also a program
# honk0 builds and runs (it erases proofs). Run from the repository root:
#   honkc/proof/testdata/run.sh build/honkc0 [target/release/honk0]
honkc=${1:-build/honkc0}
honk0=${2:-}
dir=$(dirname "$0")
cap="build/cap.sh 4G timeout 300"
fail=0
for f in "$dir"/*.honk; do
    out=$($cap "$honkc" check "$f" </dev/null 2>&1); st=$?
    out="$out
$($cap "$honkc" obligations "$f" </dev/null 2>&1)"
    want=$(sed -n 's,^// status: ,,p' "$f")
    if [ -n "$want" ] && [ "$st" != "$want" ]; then
        echo "FAIL $f: status $st, expected $want"; echo "$out" | sed 's/^/    /'; fail=1; continue
    fi
    while IFS= read -r e; do
        if ! grep -qF -- "$e" <<<"$out"; then
            echo "FAIL $f: missing: $e"; echo "$out" | sed 's/^/    /'; fail=1
        fi
    done < <(sed -n 's,^// expect: ,,p' "$f")
    if [ -n "$honk0" ]; then
        if ! $cap "$honk0" run "$f" </dev/null >/dev/null 2>&1; then
            echo "FAIL $f: honk0 run"; fail=1
        fi
    fi
done
[ $fail = 0 ] && echo "proof eval checks: ok"
exit $fail

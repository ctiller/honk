#!/usr/bin/env bash
# Gate: checks every hardware-recorded evidence proof under machine/x64/evidence/
# with honkc (asking whether there exists a tape `t` making x64m::run match the
# recorded host silicon observation) and verifies that a 1-bit tamper is rejected.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
HONKC="${HONKC:-/usr/local/google/home/ctiller/honk/build/honkc}"
if [ ! -x "$HONKC" ]; then
    HONKC="$ROOT/build/honkc"
fi

cd "$ROOT"
"$HONKC" check --stdlib stdlib machine/x64/test.honk
"$HONKC" run --stdlib stdlib machine/x64/test.honk

for f in machine/x64/evidence/*.honk; do
    echo "gate: checking $f"
    "$HONKC" check --stdlib stdlib "$f"
done

# Negative attack: flipping a single bit in OBS_0's recorded RIP must be rejected.
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT
sed 's/rip: 0x0000000000100004/rip: 0x0000000000100005/' \
    machine/x64/evidence/core_0.honk \
    | sed 's|import x64m from "..";|import x64m from "'"$ROOT"'/machine/x64";|' \
    > "$TMP_DIR/tamper.honk"
if "$HONKC" check --stdlib stdlib "$TMP_DIR/tamper.honk" >/dev/null 2>&1; then
    echo "ERROR: tampered evidence file was unexpectedly accepted!" >&2
    exit 1
fi
echo "gate: tampered observation rejected as expected"
echo "gate: ALL x64m evidence proofs passed"

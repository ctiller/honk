#!/usr/bin/env bash
# Verification gate for the 5-layer -O0 (`Alloc.SpillPlain`) honkc-vs-honki
# compiler proofs (`verify/proofs/*.honk`).
# Fails if any proof has errors, unproved/sorry/fuzz/checked obligations, or if
# an adversarial tamper test unexpectedly passes.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
HONKC="${HONKC:-$ROOT/build/honkc_v2}"

if [ ! -x "$HONKC" ]; then
  echo "gate: compiler binary not found at $HONKC" >&2
  exit 1
fi

PROOFS=(
  "verify/proofs/l4_to_l5_enc.honk"
  "verify/proofs/l4_to_l5_sse.honk"
  "verify/proofs/l4_to_l5_x64.honk"
  "verify/proofs/l3_to_l4_spill.honk"
  "verify/proofs/l2_to_l3_isel.honk"
  "verify/proofs/l1_to_l2_lower.honk"
  "verify/proofs/l0_to_l1_front.honk"
  "verify/proofs/e2e_refinement.honk"
  "verify/proofs/opt_ratchet.honk"
)

TOTAL_PROVED=0
for f in "${PROOFS[@]}"; do
  echo "gate: checking $f"
  "$HONKC" check --stdlib "$ROOT/stdlib" "$ROOT/$f"
  OUT=$("$HONKC" obligations --stdlib "$ROOT/stdlib" "$ROOT/$f")
  SUMMARY=$(printf '%s\n' "$OUT" | tail -n 1)
  echo "  $SUMMARY"
  if ! printf '%s\n' "$SUMMARY" | grep -q "0 fuzzed, 0 checked_fuzz, 0 checked, 0 sorry, 0 unverified, 0 unimplemented"; then
    echo "gate: FAIL non-proven obligation in $f!" >&2
    printf '%s\n' "$OUT" >&2
    exit 1
  fi
  N=$(printf '%s\n' "$SUMMARY" | sed -n 's/.*: \([0-9][0-9]*\) proved.*/\1/p')
  TOTAL_PROVED=$((TOTAL_PROVED + N))
done

# Adversarial tamper check: flip a bit-exact theorem in l4_to_l5_enc and assert rejection.
TMP_TAMPER="$ROOT/verify/proofs/.tamper_check_tmp.honk"
trap 'rm -f "$TMP_TAMPER"' EXIT
sed 's/!x64m::cond_holds(rflags, x64::cc(cond))/x64m::cond_holds(rflags, x64::cc(cond))/' \
  "$ROOT/verify/proofs/l4_to_l5_enc.honk" > "$TMP_TAMPER"
if "$HONKC" check --stdlib "$ROOT/stdlib" "$TMP_TAMPER" >/dev/null 2>&1; then
  echo "gate: FAIL tampered theorem unexpectedly passed!" >&2
  exit 1
fi
echo "gate: tampered theorem rejected as expected"

LEAN_BIN="${LEAN:-}"
if [ -z "$LEAN_BIN" ]; then
  if [ -x "$HOME/.elan/bin/lean" ]; then
    LEAN_BIN="$HOME/.elan/bin/lean"
  elif command -v lean >/dev/null 2>&1; then
    LEAN_BIN="$(command -v lean)"
  fi
fi
if [ -n "$LEAN_BIN" ]; then
  echo "gate: checking honkc/proof/lean/HonkRup.lean with $LEAN_BIN"
  "$LEAN_BIN" "$ROOT/honkc/proof/lean/HonkRup.lean"
  echo "gate: Lean 4 RUP soundness theorem verified"
fi

echo "gate: ALL ${#PROOFS[@]} compiler proof modules passed ($TOTAL_PROVED obligations proven, 0 sorry/fuzz/checked/unverified)"

#!/usr/bin/env bash
# honkic's gate: the Lean honkic writes for machine/x64 is accepted by Lean
# and reproduces every recorded hardware run of machine/x64/evidence/, and
# the check has teeth: a recorded observation with one bit changed, and a
# translator that mistranslates one operator, each fail it.
#   env: LEAN (default: lean on PATH, else ~/.elan/bin/lean)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LEAN="${LEAN:-$(command -v lean || echo "$HOME/.elan/bin/lean")}"
TMP="$(mktemp -d /tmp/honkic-gate-XXXXXX)"
trap 'rm -rf "$TMP"' EXIT
cd "$ROOT"

MODEL="machine/x64/state.honk machine/x64/flags.honk machine/x64/insn.honk machine/x64/softfloat.honk
  machine/x64/decode_sse.honk machine/x64/decode.honk machine/x64/exec_alu.honk machine/x64/exec_sse.honk
  machine/x64/exec.honk"

# evidence <honkic dir> <evidence dir>: prints "<agreeing> of <cases>", or nothing if Lean rejects the file.
evidence() {
  python3 -B "$1/evidence.py" "$TMP/ev.lean" $MODEL -- "$2"/*.honk
  cp "$1/Honk.lean" "$TMP/Honk.lean"
  (cd "$TMP" && "$LEAN" -o Honk.olean Honk.lean) > "$TMP/lean.out" 2>&1 || return 0
  (cd "$TMP" && LEAN_PATH="$TMP" timeout 600 "$LEAN" ev.lean) >> "$TMP/lean.out" 2>&1 || true
  if grep -q "error" "$TMP/lean.out"; then
    return 0
  fi
  sed -n 's/^evidence: \([0-9]* of [0-9]*\) cases agree$/\1/p' "$TMP/lean.out"
}

got="$(evidence honkic machine/x64/evidence)"
cases="${got##* of }"
if [ -z "$got" ] || [ "$cases" = 0 ] || [ "$got" != "$cases of $cases" ]; then
  grep -m5 -A4 "error\|failing" "$TMP/lean.out" >&2 || true
  echo "honkic gate: FAIL the Lean of machine/x64 does not reproduce the recorded runs (${got:-Lean rejects it})" >&2
  exit 1
fi
echo "honkic gate: Lean accepts honkic's machine/x64 and reproduces $got recorded hardware runs"

# One bit of one recorded observation: exactly that case must fail.
mkdir "$TMP/tampered"
cp machine/x64/evidence/*.honk "$TMP/tampered/"
python3 - "$TMP/tampered/core_0.honk" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
old = "rip: 0x0000000000100004"
at = s.index(old, s.index("let OBS_0"))
open(p, "w").write(s[:at] + "rip: 0x0000000000100005" + s[at + len(old):])
PY
got="$(evidence honkic "$TMP/tampered")"
if [ "$got" != "$((cases - 1)) of $cases" ]; then
  echo "honkic gate: FAIL a recorded observation with one bit changed still agrees ($got)" >&2
  exit 1
fi
echo "honkic gate: a recorded observation with one bit changed fails its case"

# honkic-mutation: a translator that takes `^` for `|`, a prelude whose
# unsigned `+` subtracts, and a translator that loses a `break`, must each
# fail cases.
mutant() {
  local label="$1" file="$2" old="$3" new="$4"
  rm -rf "$TMP/mutant"
  cp -r honkic "$TMP/mutant"
  python3 - "$TMP/mutant/$file" "$old" "$new" <<'PY'
import sys
p, old, new = sys.argv[1:4]
s = open(p).read()
if s.count(old) != 1:
    sys.exit(f"honkic gate: mutation pattern occurs {s.count(old)} times in {p}")
open(p, "w").write(s.replace(old, new))
PY
  got="$(evidence "$TMP/mutant" machine/x64/evidence)"
  if [ "$got" = "$cases of $cases" ]; then
    echo "honkic gate: FAIL honkic-mutation [$label] SURVIVED: every recorded run still agrees" >&2
    exit 1
  fi
  if [ -z "$got" ]; then
    grep -m3 "error" "$TMP/lean.out" >&2 || true
    echo "honkic gate: FAIL honkic-mutation [$label] ran nothing: Lean rejects the mutant's output" >&2
    exit 1
  fi
  echo "honkic gate: honkic-mutation [$label] fails the recorded runs ($got)"
}
mutant "translator: ^ as |" exprs.py '"^": "xor"' '"^": "or"'
mutant "prelude: unsigned + subtracts" Honk.lean 'def add (a b : U n) : U n := ⟨a.bv + b.bv⟩' 'def add (a b : U n) : U n := ⟨a.bv - b.bv⟩'
mutant "translator: a while left by break is taken to run out of fuel" honkic.py 'if self.loops[-1]:' 'if False:'

echo "honkic gate: passed ($cases recorded runs, 1 tampered observation, 3 honkic mutations)"

#!/usr/bin/env bash
# honkic's gate: its own cases pass (test.honk) and Lean computes from them
# what honki does (testdata/Values.lean), the Lean it writes for
# machine/x64 is accepted by Lean and reproduces every recorded hardware run
# of machine/x64/evidence/, and the check has teeth: a recorded observation
# with one bit changed, and a translator or a prelude that mistranslates,
# each fail it. This builds and runs; gate.honk decides.
#   env: LEAN (default: lean on PATH, else ~/.elan/bin/lean)
#        HONKC (default: build/honkc_cur, else build/honkc)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LEAN="${LEAN:-$(command -v lean || echo "$HOME/.elan/bin/lean")}"
HONKC="${HONKC:-$([ -x "$ROOT/build/honkc_cur" ] && echo "$ROOT/build/honkc_cur" || echo "$ROOT/build/honkc")}"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/honkic-gate-XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
cd "$ROOT"

# The model's files, and x64m.honk, which the evidence files import as "..": honkic is given every file
# honki reads.
MODEL="x64m state flags insn softfloat decode_sse decode exec_alu exec_sse exec"

# build <source> <out>
build() {
  "$HONKC" build --admit --trust=unverified -O0 --stdlib "$ROOT/stdlib" "$1" -o "$2" > "$TMP/build.txt" 2>&1 || {
    head -5 "$TMP/build.txt" >&2
    echo "honkic gate: FAIL $HONKC does not build $1" >&2
    exit 1
  }
}

# evidence <honkic> <Honk.lean> <model dir> <output>: what Lean says of the model and the cases in its evidence/.
evidence() {
  local dir="$TMP/lean"
  rm -rf "$dir"
  mkdir "$dir"
  cp "$2" "$dir/Honk.lean"
  {
    "$1" "$dir/ev.lean" $(for m in $MODEL; do echo "$3/$m.honk"; done) -- "$3"/evidence/*.honk && echo "exit $?" || echo "exit $?"
    cd "$dir"
    "$LEAN" -o Honk.olean Honk.lean && echo "exit $?" || echo "exit $?"
    LEAN_PATH="$dir" timeout 600 "$LEAN" ev.lean && echo "exit $?" || echo "exit $?"
  } > "$4" 2>&1
  cd "$ROOT"
}

build honkic/gate.honk "$TMP/gate"
build honkic/main.honk "$TMP/honkic"
build honkic/test.honk "$TMP/test"
"$TMP/test" honkic/testdata

mkdir "$TMP/cases"
cp honkic/Honk.lean honkic/testdata/Values.lean "$TMP/cases/"
cp honkic/testdata/accepted.lean "$TMP/cases/Accepted.lean"
(
  cd "$TMP/cases"
  export LEAN_PATH="$TMP/cases"
  for m in Honk Accepted Values; do
    timeout 600 "$LEAN" -o "$m.olean" "$m.lean" && echo "exit $?" || echo "exit $?"
  done
) > "$TMP/cases.txt" 2>&1
"$TMP/gate" accepted "$TMP/cases.txt"

evidence "$TMP/honkic" honkic/Honk.lean machine/x64 "$TMP/real.txt"
"$TMP/gate" runs "$TMP/real.txt"

cp -r machine/x64 "$TMP/tampered"
"$TMP/gate" edit "$TMP/tampered/evidence/core_0.honk" "rip: 0x0000000000100004" "rip: 0x0000000000100005" "let OBS_0"
evidence "$TMP/honkic" honkic/Honk.lean "$TMP/tampered" "$TMP/tampered.txt"
"$TMP/gate" tampered "$TMP/tampered.txt" core_0_case_0_alu_rr

# honkic-mutation: each must leave Lean a file it accepts and a run that disagrees.
mkdir -p "$TMP/tree"
ln -s "$ROOT/honki" "$TMP/tree/honki"
mutant() {
  local label="$1" file="$2" old="$3" new="$4"
  rm -rf "$TMP/tree/honkic"
  cp -r honkic "$TMP/tree/honkic"
  "$TMP/gate" edit "$TMP/tree/honkic/$file" "$old" "$new"
  case "$file" in
    *.honk) build "$TMP/tree/honkic/main.honk" "$TMP/mutant" ;;
    *) cp "$TMP/honkic" "$TMP/mutant" ;;
  esac
  evidence "$TMP/mutant" "$TMP/tree/honkic/Honk.lean" machine/x64 "$TMP/mutant.txt"
  "$TMP/gate" mistranslated "$TMP/mutant.txt" "$label"
}
mutant "translator: ^ as |" expr.honk 'Xor => "xor"' 'Xor => "or"'
mutant "prelude: unsigned + subtracts" Honk.lean 'def add (a b : U n) : U n := ⟨a.bv + b.bv⟩' 'def add (a b : U n) : U n := ⟨a.bv - b.bv⟩'
mutant "translator: a while left by break is taken to run out of fuel" stmt.honk 'if w.frame.done.n > 0 {' 'if false {'

echo "honkic gate: passed"

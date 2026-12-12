#!/usr/bin/env bash
# The gate of verify/proved: Lean's kernel accepts the theorems here over
# honkic's Lean of the real functions (honkc's encoder, machine/x64), on no
# axioms but Lean's own; honkic's Lean of the encoder writes the bytes the
# Honk writes; and the proof has teeth: a miscompile put into the encoder,
# a wrong machine model, a mistranslating honkic and a weaker reading of
# the statement each make it fail.
#   env: LEAN (default: lean on PATH, else ~/.elan/bin/lean)
#        HONK (default: target/release/honk0): runs enc_dump.honk
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
LEAN="${LEAN:-$(command -v lean || echo "$HOME/.elan/bin/lean")}"
HONK="${HONK:-$ROOT/target/release/honk0}"
TMP="$(mktemp -d /tmp/verify-proved-XXXXXX)"
trap 'rm -rf "$TMP"' EXIT

MODEL="state flags insn softfloat decode_sse decode exec_alu exec_sse exec"
ENCODER="honkc/be/types.honk honkc/demand/be_x64.honk honkc/be/x64/x64.honk honkc/be/x64/x64_enc.honk"
PROOFS="MovRR MovMem"
THEOREMS="Proofs.mov_rr_moves Proofs.mov_rr_alone Proofs.mov_mr_stores8"
AXIOMS="propext Quot.sound Classical.choice"

# prove <tree> <dir>: builds honkic's Lean of <tree>'s sources and checks <tree>'s proofs in <dir>.
# 0: Lean accepts every file and each theorem rests on Lean's own axioms alone. 2: Lean rejects the
# proofs. 1: there is nothing to check them against (honkic or Lean rejects the definitions).
prove() {
  local tree="$1" dir="$2" m
  mkdir -p "$dir"
  (cd "$tree" && python3 -B honkic/honkic.py "$dir/X64m.lean" $(for m in $MODEL; do echo "machine/x64/$m.honk"; done) &&
    python3 -B honkic/honkic.py "$dir/X64enc.lean" --root mov_rr --root mov_rm --root mov_mr --namespace x64 $ENCODER) > "$dir/out.txt" 2>&1 || return 1
  cp "$tree/honkic/Honk.lean" "$tree"/verify/proved/*.lean "$dir/"
  for m in Honk X64m X64enc Kernel Step; do
    (cd "$dir" && LEAN_PATH="$dir" timeout 900 "$LEAN" -o "$m.olean" "$m.lean") >> "$dir/out.txt" 2>&1 || return 1
  done
  : > "$dir/proof.txt"
  for m in $PROOFS; do
    (cd "$dir" && LEAN_PATH="$dir" timeout 1800 "$LEAN" -o "$m.olean" "$m.lean") >> "$dir/proof.txt" 2>&1 || return 2
    if grep -q "error\|sorry" "$dir/proof.txt"; then
      return 2
    fi
  done
  for m in $THEOREMS; do
    local line
    line="$(tr '\n' ' ' < "$dir/proof.txt" | sed -n "s/.*'$m' depends on axioms: \[\([^]]*\)\].*/\1/p")"
    [ -n "$line" ] || return 2
    for a in $(echo "$line" | tr ',' ' '); do
      case " $AXIOMS " in *" $a "*) ;; *) echo "error: $m rests on $a" >> "$dir/proof.txt"; return 2 ;; esac
    done
  done
}

if ! prove "$ROOT" "$TMP/real"; then
  cat "$TMP/real/out.txt" "$TMP/real/proof.txt" 2>/dev/null | grep -v "dead code" | head -30 >&2
  echo "verify/proved gate: FAIL Lean does not accept the proofs" >&2
  exit 1
fi
echo "verify/proved gate: Lean's kernel accepts $THEOREMS over the real x64::mov_rr, x64::mov_mr and x64m::step"

# honkic's Lean of the encoders writes what the Honk writes: on mov_rr's whole domain, and on mov_rm's and
# mov_mr's for every width, register and base register with nine displacements.
"$HONK" run --stdlib "$ROOT/stdlib" "$ROOT/verify/proved/enc_dump.honk" > "$TMP/honk.txt" 2> "$TMP/honk.err" || {
  head -5 "$TMP/honk.err" >&2
  echo "verify/proved gate: FAIL $HONK does not run enc_dump.honk" >&2
  exit 1
}
(cd "$TMP/real" && LEAN_PATH="$TMP/real" "$LEAN" EncDump.lean) > "$TMP/lean.txt" 2>&1
if [ "$(wc -l < "$TMP/honk.txt")" != 19456 ] || ! cmp -s "$TMP/honk.txt" "$TMP/lean.txt"; then
  diff "$TMP/honk.txt" "$TMP/lean.txt" | head -6 >&2 || true
  echo "verify/proved gate: FAIL honkic's Lean of the encoders and the Honk write different bytes" >&2
  exit 1
fi
echo "verify/proved gate: honkic's Lean of x64::mov_rr, mov_rm and mov_mr writes the Honk's bytes on all 19456 operand choices"

# mutant <label> <file> <old> <new>: the tree with <old> replaced by <new> in <file> must fail prove.
count=0
mutant() {
  local label="$1" file="$2" old="$3" new="$4"
  rm -rf "$TMP/tree" "$TMP/mutant"
  mkdir -p "$TMP/tree/honkc/be/x64" "$TMP/tree/honkc/demand" "$TMP/tree/machine" "$TMP/tree/verify"
  cp "$ROOT/honkc/be/types.honk" "$TMP/tree/honkc/be/"
  cp "$ROOT/honkc/demand/be_x64.honk" "$TMP/tree/honkc/demand/"
  cp "$ROOT/honkc/be/x64/x64.honk" "$ROOT/honkc/be/x64/x64_enc.honk" "$TMP/tree/honkc/be/x64/"
  cp -r "$ROOT/machine/x64" "$TMP/tree/machine/x64"
  cp -r "$ROOT/honkic" "$TMP/tree/honkic"
  cp -r "$ROOT/verify/proved" "$TMP/tree/verify/proved"
  python3 - "$TMP/tree/$file" "$old" "$new" <<'PY'
import sys
p, old, new = sys.argv[1:4]
s = open(p).read()
if s.count(old) != 1:
    sys.exit(f"verify/proved gate: mutation pattern occurs {s.count(old)} times in {p}")
open(p, "w").write(s.replace(old, new))
PY
  local rc=0
  prove "$TMP/tree" "$TMP/mutant" || rc=$?
  if [ "$rc" = 0 ]; then
    echo "verify/proved gate: FAIL mutation [$label] SURVIVED: the proofs still pass" >&2
    exit 1
  fi
  if [ "$rc" != 2 ]; then
    grep -v "dead code" "$TMP/mutant/out.txt" | head -5 >&2
    echo "verify/proved gate: FAIL mutation [$label] left nothing to prove against (honkic or Lean rejects the definitions)" >&2
    exit 1
  fi
  count=$((count + 1))
  echo "verify/proved gate: mutation [$label] fails the proofs: $(grep -m1 -o "error.*" "$TMP/mutant/proof.txt" | cut -c1-90)"
}

# Miscompiles in the pass: the real encoder's source, changed.
mutant "encoder: mov_rr swaps its operands" honkc/be/x64/x64_enc.honk \
  'enc_rr(c, pfx(t), wide(t), op8(t, 0x88, 0x89), src.n, dst.n, byte(t) && (rex_byte(src.n) || rex_byte(dst.n)));' \
  'enc_rr(c, pfx(t), wide(t), op8(t, 0x88, 0x89), dst.n, src.n, byte(t) && (rex_byte(src.n) || rex_byte(dst.n)));'
mutant "encoder: mov_rr leaves out the REX that spl..dil need" honkc/be/x64/x64_enc.honk \
  'enc_rr(c, pfx(t), wide(t), op8(t, 0x88, 0x89), src.n, dst.n, byte(t) && (rex_byte(src.n) || rex_byte(dst.n)));' \
  'enc_rr(c, pfx(t), wide(t), op8(t, 0x88, 0x89), src.n, dst.n, byte(t) && rex_byte(src.n));'
mutant "encoder: REX.R lands in REX.X" honkc/be/x64/x64_enc.honk \
  '| (((r >> 3) & 1) << 2) |' '| (((r >> 3) & 1) << 1) |'
mutant "encoder: a 16-bit move loses its operand-size prefix" honkc/be/x64/x64_enc.honk \
  '    return if t == be::Ty.I16 {
        0x66' '    return if t == be::Ty.I8 {
        0x66'
mutant "encoder: mov_mr writes the load's opcode" honkc/be/x64/x64_enc.honk \
  'enc_rm(c, pfx(t), wide(t), op8(t, 0x88, 0x89), src.n, m, 0, byte(t) && rex_byte(src.n));' \
  'enc_rm(c, pfx(t), wide(t), op8(t, 0x8a, 0x8b), src.n, m, 0, byte(t) && rex_byte(src.n));'
mutant "encoder: a base of rsp or r12 gets no SIB byte" honkc/be/x64/x64_enc.honk \
  'if (v.base.n & 7) == 4 {' 'if (v.base.n & 7) == 12 {'
mutant "encoder: the displacement byte is one too large" honkc/be/x64/x64_enc.honk \
  '    if md == 1 {
        put8(c, disp);' '    if md == 1 {
        put8(c, disp + 1);'
# A wrong machine model.
mutant "model: an address through rbp leaves the register out" machine/x64/insn.honk \
  '        if a.has_base {' '        if a.has_base && a.base != 5 {'
mutant "model: the decoder takes ModRM.reg from the r/m bits" machine/x64/insn.honk \
  '    reg_out = modrm_reg(b, rex_r);' '    reg_out = modrm_rm(b, rex_r);'
mutant "model: a fetched byte is not counted" machine/x64/insn.honk \
  '    let b = f.win[f.off];
    f.off += 1;' '    let b = f.win[f.off];'
mutant "model: a 32-bit write keeps the high half" machine/x64/state.honk \
  '        return val & 0xffffffff;
    }
    return val;' '        return (old_val & 0xffffffff00000000) | (val & 0xffffffff);
    }
    return val;'
# A mistranslating honkic.
mutant "honkic: << as >>" honkic/exprs.py '"<<": "shl"' '"<<": "shr"'
# A weaker reading of the statement: the theorem must not hold of it.
mutant "statement: a 32-bit store writes the low 16 bits" verify/proved/MovMem.lean \
  '  | .I32, x => U.and x (U.lit 64 0xffffffff)' '  | .I32, x => U.and x (U.lit 64 0xffff)'
mutant "statement: a 32-bit move keeps the high half" verify/proved/MovRR.lean \
  '    | .I32 => src.bv &&& 0xffffffff#64' \
  '    | .I32 => (old.bv &&& 0xffffffff00000000#64) ||| (src.bv &&& 0xffffffff#64)'

echo "verify/proved gate: passed ($THEOREMS; 19456 encodings compared; $count mutations)"

#!/usr/bin/env bash
# The gate of verify/proved: Lean's kernel accepts the theorems here over
# honkic's Lean of the real functions (honkc's encoder, machine/x64), on no
# axioms but Lean's own; honkic's Lean of the encoder writes the bytes the
# Honk writes; and the proof has teeth: a miscompile put into the encoder,
# a wrong machine model, a mistranslating honkic and a weaker reading of
# the statement each make it fail.
#   env: LEAN (default: lean on PATH, else ~/.elan/bin/lean)
#        HONK (default: target/release/honk0): runs enc_dump.honk
#        JOBS (default 4): mutations checked at once
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
LEAN="${LEAN:-$(command -v lean || echo "$HOME/.elan/bin/lean")}"
HONK="${HONK:-$ROOT/target/release/honk0}"
TMP="$(mktemp -d /tmp/verify-proved-XXXXXX)"
trap 'rm -rf "$TMP"' EXIT

MODEL="state flags insn softfloat decode_sse decode exec_alu exec_sse exec"
ENCODER="honkc/be/types.honk honkc/demand/be_x64.honk honkc/be/x64/x64.honk honkc/be/x64/x64_enc.honk"
PROOFS="Window MovRR Disp MovImm AluRR Layout Bytes Mem MovMem StoreLoad"
THEOREMS="Proofs.codeAt_of_bytes Proofs.codeAt_of_region Proofs.laid_alone Proofs.write_byte_in Proofs.read_byte_in Proofs.write_mem_in Proofs.read_mem_in Proofs.mov_rr_moves Proofs.mov_rr_alone Proofs.mov_ri_sets Proofs.mov_ri_alone Proofs.alu_rr_steps Proofs.mov_mr_stores Proofs.mov_rm_loads Proofs.mov_mr_writes Proofs.mov_rm_reads"
AXIOMS="propext Quot.sound Classical.choice"

# prove <tree> <dir>: builds honkic's Lean of <tree>'s sources and checks <tree>'s proofs in <dir>.
# 0: Lean accepts every file and each theorem rests on Lean's own axioms alone. 2: Lean rejects the
# proofs. 1: there is nothing to check them against (honkic or Lean rejects the definitions).
prove() {
  local tree="$1" dir="$2" m
  mkdir -p "$dir"
  (cd "$tree" && python3 -B honkic/honkic.py "$dir/X64m.lean" $(for m in $MODEL; do echo "machine/x64/$m.honk"; done) &&
    python3 -B honkic/honkic.py "$dir/X64enc.lean" --root mov_rr --root mov_rm --root mov_mr --root alu_rr --root mov_ri --namespace x64 $ENCODER) > "$dir/out.txt" 2>&1 || return 1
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
echo "verify/proved gate: Lean's kernel accepts $THEOREMS over the real x64::mov_rr, mov_ri, mov_mr, mov_rm, alu_rr and x64m::step"

# honkic's Lean of the encoders writes what the Honk writes: on mov_rr's whole domain, and on mov_rm's and
# mov_mr's for every width, register and base register with nine displacements, on alu_rr's whole domain, and
# on mov_ri's for every width and register with 24 constants (where the width does not take one, both end in a Check).
"$HONK" run --stdlib "$ROOT/stdlib" "$ROOT/verify/proved/enc_dump.honk" > "$TMP/honk.txt" 2> "$TMP/honk.err" || {
  head -5 "$TMP/honk.err" >&2
  echo "verify/proved gate: FAIL $HONK does not run enc_dump.honk" >&2
  exit 1
}
(cd "$TMP/real" && LEAN_PATH="$TMP/real" "$LEAN" EncDump.lean) > "$TMP/lean.txt" 2>&1
if [ "$(wc -l < "$TMP/honk.txt")" != 29184 ] || ! cmp -s "$TMP/honk.txt" "$TMP/lean.txt"; then
  diff "$TMP/honk.txt" "$TMP/lean.txt" | head -6 >&2 || true
  echo "verify/proved gate: FAIL honkic's Lean of the encoders and the Honk write different bytes" >&2
  exit 1
fi
echo "verify/proved gate: honkic's Lean of x64::mov_rr, mov_rm, mov_mr, alu_rr and mov_ri writes the Honk's bytes on all 29184 operand choices"

# mutant <label> <file> <old> <new>: the tree with <old> replaced by <new> in <file> must fail prove,
# at the proofs. Mutations are checked JOBS at once; each writes its verdict to $TMP/verdict.<n>.
JOBS="${JOBS:-4}"
count=0
one_mutant() {
  local n="$1" label="$2" file="$3" old="$4" new="$5" tree="$TMP/tree.$1" dir="$TMP/mutant.$1"
  mkdir -p "$tree/honkc/be/x64" "$tree/honkc/demand" "$tree/machine" "$tree/verify"
  cp "$ROOT/honkc/be/types.honk" "$tree/honkc/be/"
  cp "$ROOT/honkc/demand/be_x64.honk" "$tree/honkc/demand/"
  cp "$ROOT/honkc/be/x64/x64.honk" "$ROOT/honkc/be/x64/x64_enc.honk" "$tree/honkc/be/x64/"
  cp -r "$ROOT/machine/x64" "$tree/machine/x64"
  cp -r "$ROOT/honkic" "$tree/honkic"
  cp -r "$ROOT/verify/proved" "$tree/verify/proved"
  python3 - "$tree/$file" "$old" "$new" <<'PY' || { echo "FAIL mutation [$label]: its pattern is not in $file exactly once"; return; }
import sys
p, old, new = sys.argv[1:4]
s = open(p).read()
if s.count(old) != 1:
    sys.exit(1)
open(p, "w").write(s.replace(old, new))
PY
  local rc=0
  prove "$tree" "$dir" || rc=$?
  if [ "$rc" = 0 ]; then
    echo "FAIL mutation [$label] SURVIVED: the proofs still pass"
  elif [ "$rc" != 2 ]; then
    echo "FAIL mutation [$label] left nothing to prove against (honkic or Lean rejects the definitions): $(grep -v "dead code" "$dir/out.txt" | head -2 | tr '\n' ' ')"
  else
    echo "mutation [$label] fails the proofs: $(grep -m1 -o "error.*" "$dir/proof.txt" | cut -c1-90)"
  fi
  rm -rf "$tree" "$dir"
}
mutant() {
  count=$((count + 1))
  while [ "$(jobs -rp | wc -l)" -ge "$JOBS" ]; do
    wait -n || true
  done
  one_mutant "$count" "$@" > "$TMP/verdict.$count" 2>&1 &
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
mutant "encoder: alu_rr's opcode reads the other way" honkc/be/x64/x64_enc.honk \
  '    return 8 * alu_n(op) + op8(t, 0, 1);' '    return 8 * alu_n(op) + op8(t, 2, 3);'
mutant "encoder: sub and cmp trade their numbers" honkc/be/x64/x64_enc.honk \
  '        Sub => 5,
        Xor => 6,
        Cmp => 7,' '        Sub => 7,
        Xor => 6,
        Cmp => 5,'
mutant "encoder: mov_mr writes the load's opcode" honkc/be/x64/x64_enc.honk \
  'enc_rm(c, pfx(t), wide(t), op8(t, 0x88, 0x89), src.n, m, 0, byte(t) && rex_byte(src.n));' \
  'enc_rm(c, pfx(t), wide(t), op8(t, 0x8a, 0x8b), src.n, m, 0, byte(t) && rex_byte(src.n));'
mutant "encoder: mov_rm writes the store's opcode" honkc/be/x64/x64_enc.honk \
  'enc_rm(c, pfx(t), wide(t), op8(t, 0x8a, 0x8b), dst.n, m, 0, byte(t) && rex_byte(dst.n));' \
  'enc_rm(c, pfx(t), wide(t), op8(t, 0x88, 0x89), dst.n, m, 0, byte(t) && rex_byte(dst.n));'
mutant "encoder: put32 writes its halves in the wrong order" honkc/be/x64/x64.honk \
  '    put16(c, v);
    put16(c, v >> 16);' '    put16(c, v >> 16);
    put16(c, v);'
mutant "encoder: a base of rsp or r12 gets no SIB byte" honkc/be/x64/x64_enc.honk \
  'if (v.base.n & 7) == 4 {' 'if (v.base.n & 7) == 12 {'
mutant "encoder: the displacement byte is one too large" honkc/be/x64/x64_enc.honk \
  '    if md == 1 {
        put8(c, disp);' '    if md == 1 {
        put8(c, disp + 1);'
mutant "encoder: a negative 64-bit constant is written as the 32-bit move" honkc/be/x64/x64_enc.honk \
  '        if v >= 0 && v <= 0xffffffff {' '        if v >= -2147483648 && v <= 0xffffffff {'
mutant "encoder: put64 writes its halves in the wrong order" honkc/be/x64/x64.honk \
  '    put32(c, v);
    put32(c, v >> 32);' '    put32(c, v >> 32);
    put32(c, v);'
mutant "encoder: mov_ri takes the byte opcode for the wide move" honkc/be/x64/x64_enc.honk \
  '    return op8(t, 0xb0, 0xb8) + (r & 7);' '    return op8(t, 0xb8, 0xb0) + (r & 7);'
mutant "encoder: a 16-bit immediate is written as four bytes" honkc/be/x64/x64_enc.honk \
  '        I16 => put16(c, v),
        _ => put32(c, v),' '        I16 => put32(c, v),
        _ => put32(c, v),'
# A wrong machine model.
mutant "model: mov r/m, imm32 does not sign-extend its immediate" machine/x64/decode.honk \
  '        if op == 0xc6 {
            ins.size = 1;
        }
        let im, oki = fetch_sext(f, imm_bytes_for(ins.size));' '        if op == 0xc6 {
            ins.size = 1;
        }
        let im, oki = fetch_unsigned(f, imm_bytes_for(ins.size));'
mutant "model: the halves of eight fetched bytes are joined at 31 bits" machine/x64/insn.honk \
  '    return lo | (hi << 32), true;' '    return lo | (hi << 31), true;'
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
mutant "honkic: a function that calls itself is given no depth to call in" honkic/Honk.lean \
  'def callDepth : Nat := 1 <<< 16' 'def callDepth : Nat := 0'
mutant "model: the halves of four fetched bytes are joined at eight bits" machine/x64/insn.honk \
  '    return lo | (hi << 16), true;' '    return lo | (hi << 8), true;'
mutant "model: the window's bytes are read one address further on" machine/x64/insn.honk \
  'let b, ok = peek_exec(m, base + (k as! u64));' 'let b, ok = peek_exec(m, base + (k as! u64) + 1);'
mutant "model: a byte's place in its region is one further on" machine/x64/state.honk \
  'return r.data_off + ((addr - r.base) as! i64);' 'return r.data_off + ((addr - r.base) as! i64) + 1;'
mutant "model: a written byte is not marked as written" machine/x64/state.honk \
  '    m.mem[idx] = val;
    m.written[idx] = true;' '    m.mem[idx] = val;'
mutant "model: write_mem takes each byte eight bits further up" machine/x64/state.honk \
  'let b = ((val >> ((8 * k) as! u64)) & 0xff) as! u8;' 'let b = ((val >> ((8 * k + 8) as! u64)) & 0xff) as! u8;'
mutant "model: read_mem joins each byte eight bits further up" machine/x64/state.honk \
  'v |= (b as u64) << ((8 * k) as! u64);' 'v |= (b as u64) << ((8 * k + 8) as! u64);'
mutant "model: sub takes its operands the other way" machine/x64/exec_alu.honk \
  '            res = eval_sub(m, ins.size, a, b, false);' '            res = eval_sub(m, ins.size, b, a, false);'
mutant "model: a load reads one byte further on" machine/x64/exec_alu.honk \
  'return read_mem(m, effective_addr(m, a, next_rip), size);' \
  'return read_mem(m, effective_addr(m, a, next_rip) + 1, size);'
# A weaker reading of the statement: the theorem must not hold of it.
mutant "statement: a 32-bit store writes the low 16 bits" verify/proved/MovMem.lean \
  '  | .I32, x => U.and x (U.lit 64 0xffffffff)' '  | .I32, x => U.and x (U.lit 64 0xffff)'
mutant "statement: a 32-bit move keeps the high half" verify/proved/MovRR.lean \
  '    | .I32 => src.bv &&& 0xffffffff#64' \
  '    | .I32 => (old.bv &&& 0xffffffff00000000#64) ||| (src.bv &&& 0xffffffff#64)'
mutant "statement: mov_ri takes every constant at every width" verify/proved/MovImm.lean \
  'def Takes (t : x64.Ty) (v : I 64) : Prop := t = .I64 ∨ x64.imm_ok t v = .ok true' \
  'def Takes (t : x64.Ty) (v : I 64) : Prop := True'

wait
failed=0
for n in $(seq 1 "$count"); do
  verdict="$(cat "$TMP/verdict.$n" 2>/dev/null || true)"
  case "$verdict" in
    "mutation ["*"] fails the proofs:"*) echo "verify/proved gate: $verdict" ;;
    *) echo "verify/proved gate: ${verdict:-FAIL mutation $n gave no verdict}" >&2; failed=1 ;;
  esac
done
if [ "$failed" != 0 ]; then
  exit 1
fi

echo "verify/proved gate: passed ($THEOREMS; 29184 encodings compared; $count mutations)"

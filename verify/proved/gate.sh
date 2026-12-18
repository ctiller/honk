#!/usr/bin/env bash
# The gate of verify/proved: Lean's kernel accepts the theorems here over
# honkic's Lean of the real functions (honkc's encoder, machine/x64), on no
# axioms but Lean's own; honkic's Lean of the encoder writes the bytes the
# Honk writes; and the proof has teeth: a miscompile put into the encoder,
# a wrong machine model, a mistranslating honkic and a weaker reading of
# the statement each make it fail.
# This builds and runs; honkic/gate.honk decides.
#   env: LEAN (default: lean on PATH, else ~/.elan/bin/lean)
#        HONKC (default: build/honkc_cur, else build/honkc): builds honkic
#        HONK (default: target/release/honk0): runs enc_dump.honk
#        JOBS (default 1): mutations checked at once, up to 7.2 GB of memory each
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
LEAN="${LEAN:-$(command -v lean || echo "$HOME/.elan/bin/lean")}"
HONKC="${HONKC:-$([ -x "$ROOT/build/honkc_cur" ] && echo "$ROOT/build/honkc_cur" || echo "$ROOT/build/honkc")}"
HONK="${HONK:-$ROOT/target/release/honk0}"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/verify-proved-XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

MODEL="state flags insn softfloat decode_sse decode exec_alu exec_sse exec"
# (and the files they import: honkic is given every file honki reads of the program)
ENCODER="honkc/be/types.honk honkc/demand/be_x64.honk honkc/be/x64/x64.honk honkc/be/x64/x64_enc.honk
  honkc/be/x64/x64_regs.honk honkc/be/x64/x64_sse.honk honkc/be/x64/x64_abi.honk"
PROOFS="Window MovRR Disp MovImm AluRR Layout Bytes Mem MovMem StoreLoad"
THEOREMS="Proofs.codeAt_of_bytes Proofs.codeAt_of_region Proofs.laid_alone Proofs.write_byte_in Proofs.read_byte_in Proofs.write_mem_in Proofs.read_mem_in Proofs.mov_rr_moves Proofs.mov_rr_alone Proofs.mov_ri_sets Proofs.mov_ri_alone Proofs.alu_rr_steps Proofs.mov_mr_stores Proofs.mov_rm_loads Proofs.mov_mr_writes Proofs.mov_rm_reads"
AXIOMS="propext Quot.sound Classical.choice"

# build <source> <out>
build() {
  "$HONKC" build --admit --trust=unverified -O0 --stdlib "$ROOT/stdlib" "$1" -o "$2" > "$2.txt" 2>&1 || {
    head -5 "$2.txt"
    echo "verify/proved gate: FAIL $HONKC does not build $1"
    return 1
  }
}

# prove <honkic> <tree> <dir>: honkic's Lean of <tree>'s sources, and <tree>'s proofs checked against it in
# <dir>. What honkic and Lean say of the definitions goes to defs.txt, of the proofs to proofs.txt, each
# command's followed by its exit status; the first to fail is the last run.
prove() {
  local honkic="$1" tree="$2" dir="$3" m
  mkdir -p "$dir"
  logged() {
    local log="$1" rc=0
    shift
    "$@" >> "$dir/$log" 2>&1 || rc=$?
    echo "exit $rc" >> "$dir/$log"
    return "$rc"
  }
  : > "$dir/proofs.txt"
  cd "$tree"
  logged defs.txt "$honkic" "$dir/X64m.lean" --stdlib "$ROOT/stdlib" $(for m in $MODEL; do echo "machine/x64/$m.honk"; done) || return 0
  logged defs.txt "$honkic" "$dir/X64enc.lean" --stdlib "$ROOT/stdlib" --root mov_rr --root mov_rm --root mov_mr --root alu_rr --root mov_ri --namespace x64 --package honkc $ENCODER || return 0
  cp "$tree/honkic/Honk.lean" "$tree"/verify/proved/*.lean "$dir/"
  cd "$dir"
  export LEAN_PATH="$dir"
  for m in Honk X64m X64enc Kernel Step; do
    logged defs.txt timeout 900 "$LEAN" -o "$m.olean" "$m.lean" || return 0
  done
  for m in $PROOFS; do
    logged proofs.txt timeout 1800 "$LEAN" -o "$m.olean" "$m.lean" || return 0
  done
}

build "$ROOT/honkic/gate.honk" "$TMP/gate" >&2
build "$ROOT/honkic/main.honk" "$TMP/honkic" >&2

(prove "$TMP/honkic" "$ROOT" "$TMP/real")
"$TMP/gate" proved "$TMP/real" $THEOREMS -- $AXIOMS

# honkic's Lean of the encoders writes what the Honk writes: on mov_rr's whole domain, and on mov_rm's and
# mov_mr's for every width, register and base register with nine displacements, on alu_rr's whole domain, and
# on mov_ri's for every width and register with 24 constants (where the width does not take one, both end in a Check).
"$HONK" run --stdlib "$ROOT/stdlib" "$ROOT/verify/proved/enc_dump.honk" > "$TMP/honk.txt" 2> "$TMP/honk.err" || {
  head -5 "$TMP/honk.err" >&2
  echo "verify/proved gate: FAIL $HONK does not run enc_dump.honk" >&2
  exit 1
}
(cd "$TMP/real" && LEAN_PATH="$TMP/real" "$LEAN" EncDump.lean) > "$TMP/lean.txt" 2>&1 || true
"$TMP/gate" encodings "$TMP/honk.txt" "$TMP/lean.txt" 29184

# mutant <label> <proof> <file> <old> <new>: in the tree with <old> replaced by <new> in <file>, Lean must
# report an error in <proof>.lean. Mutations are checked JOBS at once; each writes its verdict to $TMP/verdict.<n>, and
# $TMP/ok.<n> where it is the right one.
JOBS="${JOBS:-1}"
count=0
one_mutant() {
  local n="$1" label="$2" proof="$3" file="$4" old="$5" new="$6" tree="$TMP/tree.$1" dir="$TMP/mutant.$1" honkic="$TMP/honkic"
  mkdir -p "$tree/machine" "$tree/verify"
  cp -r "$ROOT/honkc" "$tree/honkc"
  cp -r "$ROOT/machine/x64" "$tree/machine/x64"
  cp -r "$ROOT/honkic" "$tree/honkic"
  cp -r "$ROOT/verify/proved" "$tree/verify/proved"
  ln -s "$ROOT/honki" "$tree/honki"
  "$TMP/gate" edit "$tree/$file" "$old" "$new" || return 0
  case "$file" in
    honkic/*.honk) honkic="$tree/translator"; build "$tree/honkic/main.honk" "$honkic" || return 0 ;;
  esac
  (prove "$honkic" "$tree" "$dir")
  if "$TMP/gate" unproved "$dir" "$label" "$proof" $THEOREMS -- $AXIOMS; then
    touch "$TMP/ok.$n"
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
mutant "encoder: mov_rr swaps its operands" MovRR honkc/be/x64/x64_enc.honk \
  'enc_rr(c, pfx(t), wide(t), op8(t, 0x88, 0x89), src.n, dst.n, byte(t) && (rex_byte(src.n) || rex_byte(dst.n)));' \
  'enc_rr(c, pfx(t), wide(t), op8(t, 0x88, 0x89), dst.n, src.n, byte(t) && (rex_byte(src.n) || rex_byte(dst.n)));'
mutant "encoder: mov_rr leaves out the REX that spl..dil need" MovRR honkc/be/x64/x64_enc.honk \
  'enc_rr(c, pfx(t), wide(t), op8(t, 0x88, 0x89), src.n, dst.n, byte(t) && (rex_byte(src.n) || rex_byte(dst.n)));' \
  'enc_rr(c, pfx(t), wide(t), op8(t, 0x88, 0x89), src.n, dst.n, byte(t) && rex_byte(src.n));'
mutant "encoder: REX.R lands in REX.X" MovRR honkc/be/x64/x64_enc.honk \
  '| (((r >> 3) & 1) << 2) |' '| (((r >> 3) & 1) << 1) |'
mutant "encoder: a 16-bit move loses its operand-size prefix" MovRR honkc/be/x64/x64_enc.honk \
  '    return if t == be::Ty.I16 {
        0x66' '    return if t == be::Ty.I8 {
        0x66'
mutant "encoder: alu_rr's opcode reads the other way" AluRR honkc/be/x64/x64_enc.honk \
  '    return 8 * alu_n(op) + op8(t, 0, 1);' '    return 8 * alu_n(op) + op8(t, 2, 3);'
mutant "encoder: sub and cmp trade their numbers" AluRR honkc/be/x64/x64_enc.honk \
  '        Sub => 5,
        Xor => 6,
        Cmp => 7,' '        Sub => 7,
        Xor => 6,
        Cmp => 5,'
mutant "encoder: mov_mr writes the load's opcode" MovMem honkc/be/x64/x64_enc.honk \
  'enc_rm(c, pfx(t), wide(t), op8(t, 0x88, 0x89), src.n, m, 0, byte(t) && rex_byte(src.n));' \
  'enc_rm(c, pfx(t), wide(t), op8(t, 0x8a, 0x8b), src.n, m, 0, byte(t) && rex_byte(src.n));'
mutant "encoder: mov_rm writes the store's opcode" MovMem honkc/be/x64/x64_enc.honk \
  'enc_rm(c, pfx(t), wide(t), op8(t, 0x8a, 0x8b), dst.n, m, 0, byte(t) && rex_byte(dst.n));' \
  'enc_rm(c, pfx(t), wide(t), op8(t, 0x88, 0x89), dst.n, m, 0, byte(t) && rex_byte(dst.n));'
mutant "encoder: put32 writes its halves in the wrong order" MovImm honkc/be/x64/x64.honk \
  '    put16(c, v);
    put16(c, v >> 16);' '    put16(c, v >> 16);
    put16(c, v);'
mutant "encoder: a base of rsp or r12 gets no SIB byte" MovMem honkc/be/x64/x64_enc.honk \
  'if (v.base.n & 7) == 4 {' 'if (v.base.n & 7) == 12 {'
mutant "encoder: the displacement byte is one too large" MovMem honkc/be/x64/x64_enc.honk \
  '    if md == 1 {
        put8(c, disp);' '    if md == 1 {
        put8(c, disp + 1);'
mutant "encoder: a negative 64-bit constant is written as the 32-bit move" MovImm honkc/be/x64/x64_enc.honk \
  '        if v >= 0 && v <= 0xffffffff {' '        if v >= -2147483648 && v <= 0xffffffff {'
mutant "encoder: put64 writes its halves in the wrong order" MovImm honkc/be/x64/x64.honk \
  '    put32(c, v);
    put32(c, v >> 32);' '    put32(c, v >> 32);
    put32(c, v);'
mutant "encoder: mov_ri takes the byte opcode for the wide move" MovImm honkc/be/x64/x64_enc.honk \
  '    return op8(t, 0xb0, 0xb8) + (r & 7);' '    return op8(t, 0xb8, 0xb0) + (r & 7);'
mutant "encoder: a 16-bit immediate is written as four bytes" MovImm honkc/be/x64/x64_enc.honk \
  '        I16 => put16(c, v),
        _ => put32(c, v),' '        I16 => put32(c, v),
        _ => put32(c, v),'
# A wrong machine model.
mutant "model: mov r/m, imm32 does not sign-extend its immediate" MovImm machine/x64/decode.honk \
  '        if op == 0xc6 {
            ins.size = 1;
        }
        let im, oki = fetch_sext(f, imm_bytes_for(ins.size));' '        if op == 0xc6 {
            ins.size = 1;
        }
        let im, oki = fetch_unsigned(f, imm_bytes_for(ins.size));'
mutant "model: the halves of eight fetched bytes are joined at 31 bits" MovImm machine/x64/insn.honk \
  '    return lo | (hi << 32), true;' '    return lo | (hi << 31), true;'
mutant "model: an address through rbp leaves the register out" MovMem machine/x64/insn.honk \
  '        if a.has_base {' '        if a.has_base && a.base != 5 {'
mutant "model: the decoder takes ModRM.reg from the r/m bits" MovRR machine/x64/insn.honk \
  '    reg_out = modrm_reg(b, rex_r);' '    reg_out = modrm_rm(b, rex_r);'
mutant "model: a fetched byte is not counted" MovRR machine/x64/insn.honk \
  '    let b = f.win[f.off];
    f.off += 1;' '    let b = f.win[f.off];'
mutant "model: a 32-bit write keeps the high half" MovRR machine/x64/state.honk \
  '        return val & 0xffffffff;
    }
    return val;' '        return (old_val & 0xffffffff00000000) | (val & 0xffffffff);
    }
    return val;'
# A mistranslating honkic.
mutant "honkic: << as >>" MovRR honkic/expr.honk 'Shl => "shl"' 'Shl => "shr"'
mutant "honkic: a function that calls itself is given no depth to call in" MovImm honkic/Honk.lean \
  'def callDepth : Nat := 1 <<< 16' 'def callDepth : Nat := 0'
mutant "model: the halves of four fetched bytes are joined at eight bits" MovImm machine/x64/insn.honk \
  '    return lo | (hi << 16), true;' '    return lo | (hi << 8), true;'
mutant "model: the window's bytes are read one address further on" Window machine/x64/insn.honk \
  'let b, ok = peek_exec(m, base + (k as! u64));' 'let b, ok = peek_exec(m, base + (k as! u64) + 1);'
mutant "model: a byte's place in its region is one further on" MovRR machine/x64/state.honk \
  'return r.data_off + ((addr - r.base) as! i64);' 'return r.data_off + ((addr - r.base) as! i64) + 1;'
mutant "model: a written byte is not marked as written" Bytes machine/x64/state.honk \
  '    m.mem[idx] = val;
    m.written[idx] = true;' '    m.mem[idx] = val;'
mutant "model: write_mem takes each byte eight bits further up" Mem machine/x64/state.honk \
  'let b = ((val >> ((8 * k) as! u64)) & 0xff) as! u8;' 'let b = ((val >> ((8 * k + 8) as! u64)) & 0xff) as! u8;'
mutant "model: read_mem joins each byte eight bits further up" Mem machine/x64/state.honk \
  'v |= (b as u64) << ((8 * k) as! u64);' 'v |= (b as u64) << ((8 * k + 8) as! u64);'
mutant "model: sub takes its operands the other way" AluRR machine/x64/exec_alu.honk \
  '            res = eval_sub(m, ins.size, a, b, false);' '            res = eval_sub(m, ins.size, b, a, false);'
mutant "model: a load reads one byte further on" MovMem machine/x64/exec_alu.honk \
  'return read_mem(m, effective_addr(m, a, next_rip), size);' \
  'return read_mem(m, effective_addr(m, a, next_rip) + 1, size);'
# A weaker reading of the statement: the theorem must not hold of it.
mutant "statement: a 32-bit store writes the low 16 bits" MovMem verify/proved/MovMem.lean \
  '  | .I32, x => U.and x (U.lit 64 0xffffffff)' '  | .I32, x => U.and x (U.lit 64 0xffff)'
mutant "statement: a 32-bit move keeps the high half" MovRR verify/proved/MovRR.lean \
  '    | .I32 => src.bv &&& 0xffffffff#64' \
  '    | .I32 => (old.bv &&& 0xffffffff00000000#64) ||| (src.bv &&& 0xffffffff#64)'
mutant "statement: mov_ri takes every constant at every width" MovImm verify/proved/MovImm.lean \
  'def Takes (t : x64.Ty) (v : I 64) : Prop := t = .I64 ∨ x64.imm_ok t v = .ok true' \
  'def Takes (t : x64.Ty) (v : I 64) : Prop := True'

wait
failed=0
for n in $(seq 1 "$count"); do
  echo "verify/proved gate: $(cat "$TMP/verdict.$n" 2>/dev/null)"
  [ -e "$TMP/ok.$n" ] || failed=1
done
if [ "$failed" != 0 ]; then
  echo "verify/proved gate: FAIL a mutation above has the wrong verdict, or none" >&2
  exit 1
fi

echo "verify/proved gate: passed ($count mutations)"

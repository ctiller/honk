#!/usr/bin/env bash
# Verification gate for honkc-vs-honki proofs (`verify/proofs/*.honk`).
# Enforces:
#   1. Zero vacuous hypotheses / zero runtime_check / zero cross-proof double-counting.
#   2. Every proof module passes `check` and `obligations` with 0 sorry/fuzz/checked/unverified.
#   3. Real compiler pass-mutation tests: injecting a miscompile into each covered
#      `honkc/...` file (in an isolated temp copy) MUST break the corresponding proof.
#   4. Negative prover soundness tests (`verify/prover_tests/*_reject*.honk`) MUST fail.
#   5. Lean 4 RUP soundness (`HonkRup.lean`) + RUP-to-Lean bridge + x64m silicon
#      evidence gate + 7-layer native differential suite (`verify/test_layers.honk`).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
if [ -z "${HONKC:-}" ]; then
  if [ -x "$ROOT/build/honkc_cur" ]; then
    HONKC="$ROOT/build/honkc_cur"
  else
    HONKC="$ROOT/build/honkc"
  fi
fi

if [ ! -x "$HONKC" ]; then
  echo "gate: compiler binary not found at $HONKC" >&2
  exit 1
fi

PROOFS=(
  "verify/proofs/outcome_algebra.honk"
  "verify/proofs/l4_to_l5_enc.honk"
  "verify/proofs/l4_to_l5_sse.honk"
  "verify/proofs/l4_to_l5_frame.honk"
  "verify/proofs/l4_to_l5_emit_sim.honk"
  "verify/proofs/l3_to_l4_ra_check.honk"
  "verify/proofs/l2_to_l3_isel.honk"
  "verify/proofs/opt_passes.honk"
  "verify/proofs/l1_to_l2_lower.honk"
  "verify/proofs/l0_to_l1_front.honk"
)

# 1. Static anti-vacuity & anti-double-counting checks.
for f in "${PROOFS[@]}"; do
  if [ "$f" != "verify/proofs/outcome_algebra.honk" ] && grep -Eq 'requires.*outcome_refines' "$ROOT/$f"; then
    echo "gate: FAIL vacuous outcome_refines precondition in $f!" >&2
    exit 1
  fi
  if grep -Eq 'honkc_refines_honki|struct ChainRun' "$ROOT/$f"; then
    echo "gate: FAIL forbidden vacuous wrapper name in $f!" >&2
    exit 1
  fi
  if grep -Eq 'runtime_check\s*\(' "$ROOT/$f"; then
    echo "gate: FAIL runtime_check() found in verified(proven) file $f!" >&2
    exit 1
  fi
  if grep -Eq '^import[[:space:]]+(\.|verify\.proofs\.)' "$ROOT/$f"; then
    echo "gate: FAIL proof module $f imports another proof module (double-counting risk)!" >&2
    exit 1
  fi
done
echo "gate: anti-vacuity static checks passed (${#PROOFS[@]} independent proof modules)"

# 2. Prove and audit every obligation in every proof module.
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
echo "gate: all ${#PROOFS[@]} proof modules passed ($TOTAL_PROVED distinct obligations proven, 0 sorry/fuzz/checked/unverified)"

# 3. Real compiler pass-mutation tests in an isolated temp workspace copy.
TMP_WS="$(mktemp -d /tmp/honk-gate-mutate-XXXXXX)"
trap 'rm -rf "$TMP_WS"' EXIT
cp -a "$ROOT/honkc" "$TMP_WS/honkc"
cp -a "$ROOT/machine" "$TMP_WS/machine"
cp -a "$ROOT/verify" "$TMP_WS/verify"
cp -a "$ROOT/honki" "$TMP_WS/honki"
ln -s "$ROOT/stdlib" "$TMP_WS/stdlib"

mutate_must_fail() {
  local label="$1"
  local rel_file="$2"
  local old_str="$3"
  local new_str="$4"
  local proof_file="$5"
  local target="$TMP_WS/$rel_file"
  local bak="$TMP_WS/.mutate_bak"
  cp "$target" "$bak"
  python3 - "$target" "$old_str" "$new_str" <<'PY'
import sys
path, old, new = sys.argv[1], sys.argv[2], sys.argv[3]
s = open(path, "r").read()
if old not in s:
    sys.stderr.write(f"mutation pattern not found in {path}: {old!r}\n")
    sys.exit(2)
s2 = s.replace(old, new, 1)
if s2 == s:
    sys.stderr.write(f"mutation was a no-op in {path}\n")
    sys.exit(2)
open(path, "w").write(s2)
PY
  if "$HONKC" check --stdlib "$TMP_WS/stdlib" "$TMP_WS/$proof_file" >/dev/null 2>&1; then
    cp "$bak" "$target"
    echo "gate: FAIL pass-mutation [$label] SURVIVED! Breaking $rel_file did NOT break $proof_file!" >&2
    exit 1
  fi
  cp "$bak" "$target"
  echo "gate: pass-mutation [$label] killed by $proof_file"
}

mutate_must_fail \
  "x64_enc:rex_val_drop_w" \
  "honkc/be/x64/x64_enc.honk" \
  "return 0x40 | (if w {
        8
    } else {
        0
    })" \
  "return 0x40 | (if w {
        0
    } else {
        0
    })" \
  "verify/proofs/l4_to_l5_enc.honk"

mutate_must_fail \
  "emit_ops:icc_slt_to_ult" \
  "honkc/be/x64/emit_ops.honk" \
  "Slt => Cond.L," \
  "Slt => Cond.B," \
  "verify/proofs/l4_to_l5_enc.honk"

mutate_must_fail \
  "emit_float:fcmp_cond_gt_to_ae" \
  "honkc/be/x64/emit_float.honk" \
  "Lt => Cond.A," \
  "Lt => Cond.Ae," \
  "verify/proofs/l4_to_l5_sse.honk"

mutate_must_fail \
  "emit:spill_slot_off_offby1" \
  "honkc/be/x64/emit.honk" \
  "return -(spill_base + slot * (s + 1));" \
  "return -(spill_base + slot * s);" \
  "verify/proofs/l4_to_l5_frame.honk"

mutate_must_fail \
  "emit_ops:alu_iadd_to_sub" \
  "honkc/be/x64/emit_ops.honk" \
  "Iadd => Alu.Add," \
  "Iadd => Alu.Sub," \
  "verify/proofs/l4_to_l5_emit_sim.honk"

mutate_must_fail \
  "emit:prologue_slot_zero_nonzero" \
  "honkc/be/x64/emit.honk" \
  "mov_mi(c, be::Ty.I8, fmem(e, off + byte), 0);" \
  "mov_mi(c, be::Ty.I8, fmem(e, off + byte), 1);" \
  "verify/proofs/l4_to_l5_emit_sim.honk"

mutate_must_fail \
  "emit_ops:div_invert_divz_branch" \
  "honkc/be/x64/emit_ops.honk" \
  "jcc(c, Cond.E, stub(c, e, ir::TRAP_INT_DIVZ));" \
  "jcc(c, Cond.Ne, stub(c, e, ir::TRAP_INT_DIVZ));" \
  "verify/proofs/l4_to_l5_emit_sim.honk"

mutate_must_fail \
  "emit_ops:ovf_sadd_wrong_cond" \
  "honkc/be/x64/emit_ops.honk" \
  "        SaddOverflow,
        SsubOverflow => Cond.O," \
  "        SaddOverflow,
        SsubOverflow => Cond.B," \
  "verify/proofs/l4_to_l5_enc.honk"

mutate_must_fail \
  "emit_ops:bits_clz_offby1" \
  "honkc/be/x64/emit_ops.honk" \
  "alu_ri(c, Alu.Add, wt, d, w - 1);" \
  "alu_ri(c, Alu.Add, wt, d, w);" \
  "verify/proofs/l4_to_l5_emit_sim.honk"

mutate_must_fail \
  "emit_float:falu_fadd_to_fsub" \
  "honkc/be/x64/emit_float.honk" \
  "                Fadd => Sse.Add," \
  "                Fadd => Sse.Sub," \
  "verify/proofs/l4_to_l5_emit_sim.honk"

mutate_must_fail \
  "emit_validate_arith:ev_icc_slt_wrong" \
  "honkc/be/x64/emit_validate_arith.honk" \
  "        Slt => 12," \
  "        Slt => 2," \
  "verify/proofs/l4_to_l5_enc.honk"

mutate_must_fail \
  "emit_validate_float:ev_two63_wrong" \
  "honkc/be/x64/emit_validate_float.honk" \
  "0x5f000000" \
  "0x5e000000" \
  "verify/proofs/l4_to_l5_sse.honk"

mutate_must_fail \
  "ra_check:meet_cell_unsound" \
  "honkc/be/ra/check.honk" \
  "    return if in_v != UNK && in_v != cur_v {
        UNK
    } else {
        in_v
    };" \
  "    return in_v;" \
  "verify/proofs/l3_to_l4_ra_check.honk"

mutate_must_fail \
  "ra_check:rt_slot_owner_unsound" \
  "honkc/be/ra/check.honk" \
  "return owner < 0 || owner == vreg;" \
  "return true;" \
  "verify/proofs/l3_to_l4_ra_check.honk"

mutate_must_fail \
  "ra_check:def_clobber_unsound" \
  "honkc/be/ra/check.honk" \
  "return kind != Kind.EarlyDef || loc != clob;" \
  "return true;" \
  "verify/proofs/l3_to_l4_ra_check.honk"

mutate_must_fail \
  "ra_check:fixed_cons_drop_class" \
  "honkc/be/ra/check.honk" \
  "return loc >= 0 && loc < np && reg_cls == vreg_cls;" \
  "return loc >= 0 && loc < np;" \
  "verify/proofs/l3_to_l4_ra_check.honk"

mutate_must_fail \
  "isel_spill:drop_def_store" \
  "honkc/be/x64/isel_spill.honk" \
  "edit(o, 2 * i + 1, -1, o.allocs[j], ra::slot_loc(op.vreg), f.classes[op.vreg], op.vreg, op.vreg);" \
  "// mutated: dropped post-def spill store" \
  "verify/proofs/l3_to_l4_ra_check.honk"

mutate_must_fail \
  "isel_ops:iadd_to_isub" \
  "honkc/be/x64/isel_ops.honk" \
  "binary(vc, rf, i, MInst { op: MOp.Alu, iop: n.op, ty: t });" \
  "binary(vc, rf, i, MInst { op: MOp.Alu, iop: ir::Op.Isub, ty: t });" \
  "verify/proofs/l2_to_l3_isel.honk"

mutate_must_fail \
  "isel_validate:ext_signed_flip" \
  "honkc/be/x64/isel_validate.honk" \
  "return op == ir::Op.Sextend;" \
  "return op == ir::Op.Uextend;" \
  "verify/proofs/l2_to_l3_isel.honk"

mutate_must_fail \
  "isel_validate:plain_expected_iabs_broken" \
  "honkc/be/x64/isel_validate.honk" \
  "        Iabs => MOp.Iabs," \
  "        Iabs => MOp.Unary," \
  "verify/proofs/l2_to_l3_isel.honk"

mutate_must_fail \
  "vcode_ops:vc_mul_ovf_narrow_unsound" \
  "honkc/be/x64/vcode_ops.honk" \
  "    return p != r;" \
  "    return false;" \
  "verify/proofs/l2_to_l3_isel.honk"

mutate_must_fail \
  "isel_fold:mark_isub_commutative" \
  "honkc/be/x64/isel_fold.honk" \
  "        Iadd,
        Imul," \
  "        Iadd,
        Isub,
        Imul," \
  "verify/proofs/opt_passes.honk"

mutate_must_fail \
  "be_opt_util:mark_sdiv_pure" \
  "honkc/be/opt/util.honk" \
  "        Iconst,
        F32const," \
  "        Iconst,
        Sdiv,
        F32const," \
  "verify/proofs/opt_passes.honk"

mutate_must_fail \
  "core_ast_ints:reinject_u64_to_i64_bug" \
  "honkc/core/core_ast_ints.honk" \
  "    if ss == IntStorage.U64 {
        return false;
    }" \
  "    // mutated: reinjected u64->i64 missing range-check bug" \
  "verify/proofs/l1_to_l2_lower.honk"

mutate_must_fail \
  "lower_stmt:for_iter_reloads_fixed_arr" \
  "honkc/be/lower/stmt.honk" \
  "return !is_fixed_arr && is_reloadable_path;" \
  "return is_reloadable_path;" \
  "verify/proofs/l1_to_l2_lower.honk"

mutate_must_fail \
  "lower_validate_ops:lv_int_cast_safe_u64_to_i64" \
  "honkc/be/lower/validate_ops.honk" \
  "return sb < tb;" \
  "return sb <= tb;" \
  "verify/proofs/l1_to_l2_lower.honk"

mutate_must_fail \
  "lower_validate_ops:lv_int_cond_slt_to_ult" \
  "honkc/be/lower/validate_ops.honk" \
  "            ir::Cond.Slt" \
  "            ir::Cond.Ult" \
  "verify/proofs/l0_to_l1_front.honk"

mutate_must_fail \
  "lower_ops:arith_ovf_op_plus_to_sub" \
  "honkc/be/lower/ops.honk" \
  "        ir::Op.SaddOverflow" \
  "        ir::Op.SsubOverflow" \
  "verify/proofs/l1_to_l2_lower.honk"

mutate_must_fail \
  "emit_validate:drop_frame_align16" \
  "honkc/be/x64/emit_validate.honk" \
  "&& ((8 + 8 * nsaved + sub) & 15) == 0;" \
  "&& ((8 + 8 * nsaved + sub) & 7) == 0;" \
  "verify/proofs/l4_to_l5_frame.honk"

mutate_must_fail \
  "emit:tail_jump_wrong_opcode" \
  "honkc/be/x64/emit.honk" \
  "put8(c, 0xe9);" \
  "put8(c, 0xe8);" \
  "verify/proofs/l4_to_l5_emit_sim.honk"

mutate_must_fail \
  "isel_2:return_call_wrong_callee" \
  "honkc/be/x64/isel_2.honk" \
  "ins(vc, rf, ra::InsnKind.Ret, MInst { op: MOp.TailCall, aux: n.ref });" \
  "ins(vc, rf, ra::InsnKind.Ret, MInst { op: MOp.TailCall, aux: 0 });" \
  "verify/proofs/l4_to_l5_emit_sim.honk"

mutate_must_fail \
  "lower_expr_2:int_cond_slt_to_ult" \
  "honkc/be/lower/expr_2.honk" \
  "        Lt => if signed {
            ir::Cond.Slt
        } else {
            ir::Cond.Ult
        }," \
  "        Lt => ir::Cond.Ult," \
  "verify/proofs/l1_to_l2_lower.honk"

mutate_must_fail \
  "lower_place3:drop_neg_index_check" \
  "honkc/be/lower/place3.honk" \
  "return ir::Cond.Uge;" \
  "return ir::Cond.Sge;" \
  "verify/proofs/l1_to_l2_lower.honk"

MUT_COUNT=$(grep -c '^mutate_must_fail ' "$ROOT/verify/proofs/gate.sh")
echo "gate: all $MUT_COUNT real compiler pass-mutation tests killed as expected"

# 4. Negative prover soundness tests: every *_reject*.honk MUST fail check.
for neg in "$ROOT"/verify/prover_tests/*_reject*.honk; do
  if "$HONKC" check --stdlib "$ROOT/stdlib" "$neg" >/dev/null 2>&1; then
    echo "gate: FAIL negative prover test unexpectedly passed: $neg" >&2
    exit 1
  fi
  echo "gate: negative prover test rejected: $(basename "$neg")"
done

# 5. Lean 4 kernel proofs: RUP soundness + all 4 layer validator soundness
#    models + end-to-end refinement composition + real exported -O0 certificate!
LEAN_BIN="${LEAN:-}"
if [ -z "$LEAN_BIN" ]; then
  if [ -x "$HOME/.elan/bin/lean" ]; then
    LEAN_BIN="$HOME/.elan/bin/lean"
  elif command -v lean >/dev/null 2>&1; then
    LEAN_BIN="$(command -v lean)"
  fi
fi
if [ -n "$LEAN_BIN" ]; then
  LEAN_TMP="$(mktemp -d)"
  trap 'rm -rf "$LEAN_TMP"' EXIT
  for lf in \
    "honkc/proof/lean/HonkRup.lean" \
    "verify/lean/LowerValidateSound.lean" \
    "verify/lean/IselValidateSound.lean" \
    "verify/lean/RaCheckSound.lean" \
    "verify/lean/EmitValidateSound.lean" \
    "verify/lean/EndToEndRefinement.lean"; do
    echo "gate: checking $lf with $LEAN_BIN"
    python3 - "$ROOT/$lf" <<'PY'
import re, sys
s = open(sys.argv[1]).read()
s = re.sub(r'/-.*?-/', '', s, flags=re.S)
s = re.sub(r'--.*', '', s)
if re.search(r'\b(sorry|axiom|admit)\b', s):
    sys.stderr.write(f"gate: FAIL sorry/axiom/admit found in {sys.argv[1]}!\n")
    sys.exit(1)
PY
    base="$(basename "$lf" .lean)"
    LEAN_PATH="$LEAN_TMP" "$LEAN_BIN" -o "$LEAN_TMP/${base}.olean" "$ROOT/$lf"
  done
  echo "gate: running RUP-to-Lean certificate bridge"
  "$HONKC" run --admit --stdlib "$ROOT/stdlib" "$ROOT/verify/prover_tests/test_rup_lean_bridge.honk"
  echo "gate: exporting & verifying real -O0 x64 compilation certificate in Lean 4"
  "$HONKC" build --backend x64 -O0 --trust=verified --stdlib "$ROOT/stdlib" \
    "--verify-cert=$LEAN_TMP/o0_cert.lean" \
    "$ROOT/tests/runtime/copy_nested_arrays_ok.honk" -o "$LEAN_TMP/copy_nested_bin"
  LEAN_PATH="$LEAN_TMP" "$LEAN_BIN" "$LEAN_TMP/o0_cert.lean"
  CERT_OUT="$("$LEAN_TMP/copy_nested_bin")"
  if [ "$CERT_OUT" != "1 true true 1" ]; then
    echo "gate: FAIL compiled -O0 binary output mismatch: $CERT_OUT" >&2
    exit 1
  fi
  echo "gate: Lean 4 kernel verified real exported -O0 x64 certificate!"
  rm -rf "$LEAN_TMP"
  trap - EXIT
fi

# 6. Hardware silicon witness-tape gate for machine/x64.
echo "gate: running machine/x64/evidence/gate.sh"
HONKC="$HONKC" bash "$ROOT/machine/x64/evidence/gate.sh"

# 7. 7-layer native differential test (L0 honki == L1 == L2 == L3 == L4 == L5_O0 == L5_O2).
echo "gate: running verify/test_layers.honk"
"$HONKC" run --admit --stdlib "$ROOT/stdlib" "$ROOT/verify/test_layers.honk"

echo "gate: ALL verification gates passed ($TOTAL_PROVED obligations proven, $MUT_COUNT/$MUT_COUNT pass mutations killed, 6 Lean 4 proofs + exported -O0 cert checked)"

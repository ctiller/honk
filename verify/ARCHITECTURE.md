# Verifying `honkc` against `honki`

Compiler verification, compile-time translation validation, and differential
testing of `honkc` (with focus on the minimal `-O0` pipeline) against `honki`
(targets §5.1, §5.3).

## 1. Refinement target & `-O0` pipeline

For every program `p` accepted by `honki` (with platform effects handled by pure
tape-driven Honk handlers and `honki`'s stack model parameterized by emitted
frame sizes per §5.1), every machine tape `t_m`, and every machine fuel `fuel_m`:

* If `x64m::run(compile(p), init, t_m, fuel_m)` ends with outcome `o` (return
  value / exit status, unhandled `Check` kind, or `Abort`) and trace `tr`, then
  there exist `t_h` and `fuel_h` such that `honki` ends with `o` and `tr`, or
  ends in `OUT_REQUIRES` or `OUT_HOLE`.
* If `x64m::run` exhausts `fuel_m` with partial trace `tr`, then there exist
  `t_h` and `fuel_h` such that `honki` emits a trace with prefix `tr`, or ends
  in `OUT_REQUIRES` or `OUT_HOLE`.

At `-O0` (`honkc build/run/test -O0`), `honkc` runs ZERO unverified passes:
* `PASS_FRONT_OPT` (inlining / base-case / loop shaping) is disabled (`stage_passes.honk`).
* `be/opt` IR optimization passes are skipped (`stage_ir_opt.honk`).
* On `--backend x64`, `Alloc.SpillPlain` is ALWAYS selected (`stage_x64.honk`):
  `lower_plain` (no `isel_fold`, no `frameless`, no `ipra`, no `pow2_splat`/`lane_max`)
  -> `x64::validate_plain_isel` -> `x64::alloc_spill` -> `ra::check`
  -> `x64::emit` -> `x64::validate_plain_emit`.

No single end-to-end mechanized theorem establishes the whole-compiler claim
from `honki` AST all the way to `x64m` yet. `verify/proofs/outcome_algebra.honk`
proves only reflexivity and transitivity of abstract `Outcome` values.

## 2. Anti-vacuity invariants (enforced by `verify/proofs/gate.sh`)

1. **Pass-mutation golden rule**: every proof module covering a compiler pass
   has negative tamper test(s) in `verify/proofs/gate.sh` that inject a real
   miscompile into `honkc/...` in an isolated temp workspace copy and assert
   that the corresponding proof fails (18/18 real compiler mutations killed).
2. **Zero vacuous hypotheses**: no theorem assumes `outcome_refines` across
   layers as a `requires` precondition, and no proof module imports another
   proof module (no double-counted obligations).
3. **Zero shadow copies**: proofs invoke the real functions in `honki/`,
   `honkc/`, and `machine/x64/` directly.
4. **Honest scope accounting**: universal symbolic proofs (`bv_decide`),
   machine-checked Lean 4 inductive CFG proofs, per-compilation translation
   validators, closed proof-by-evaluation checks, and differential tests are
   tracked separately below.

## 3. Layer status and proof architecture

| Layer | Boundary | Universal symbolic proofs (Honk `bv_decide`) | Machine-checked Lean 4 CFG proofs | Per-compilation validator (`-O0` x64) | Closed eval & differential | Unproved / TCB gap |
|---|---|---|---|---|---|---|
| L4 -> L5 | `be/x64/{x64_enc,x64_sse,x64_vec,emit*,emit_validate*}` -> `machine/x64` | REX/ModRM/SIB/opcode/disp/imm/cond/flags/wty/SSE/fcmp/frame-layout & `emit_validate` alignment/spill-disp/rel8/rel32 cores (`l4_to_l5_{enc,sse,frame}`) | `verify/lean/EmitValidateSound.lean` (`emit_validate_cfg_sound`: arbitrary CFG & fuel induction) | `x64::validate_plain_emit` (`emit_validate*.honk`): frame/alignment, pool, prologue/epilogue, fixups/relocs/traps, lockstep edit & MInst byte decoding on every `SpillPlain` function | `emit` + `link_obj` + `x64m` vs `vc_run`/`ir::run` incl. `TailCall`, `BrTable`, 3-val hidden return (`l4_to_l5_emit_sim`); silicon witness tapes (`machine/x64/evidence/`) | Connecting `emit_validate.honk` implementation directly to `EmitValidateSound.lean` model; ELF linker & runtime stubs |
| L3 -> L4 | `be/x64/isel_spill` / `be/ra` -> `vcode_interp` | `ra::check` transition & constraint cores (`lidx_pure`, `meet_cell`, `apply_dst_*`, `void_stale_cell`, `def_void_cell`, `def_collision_kind`, `cons_ok_pure`, `reuse_loc_ok`, `use_val_ok`, `edit_*`, `callee_saved_written_ok`) over `be/ra/check.honk` (`l3_to_l4_ra_check`) | `verify/lean/RaCheckSound.lean` (`ra_check_cfg_sound`: arbitrary CFG fixpoint & fuel induction) | `ra::check` enforced on ALL allocators (`Ra`, `Ion`, `Spill`, `SpillPlain`) in `emit_obj.honk` | Direct `alloc_spill` -> `ra::check` -> `vc_run(L3) == vc_run(L4)` incl. 16-param & 18-param loops (`l3_to_l4_ra_check`); `be/ra/test.honk` (47,251 checks) | Connecting `be/ra/check.honk` implementation directly to `RaCheckSound.lean` model; multi-frame call-stack induction |
| L2 -> L3 | `be/x64/isel*` (`lower_plain`) -> `vcode_interp` | Scalar ALU/icmp/shift/ext/ovf/type/class/size + `isel_validate` rule-table cores over `ir::interp_ops`, `vcode_ops`, `isel*`, `isel_validate` (`l2_to_l3_isel`) | `verify/lean/IselValidateSound.lean` (`isel_validate_cfg_sound`: lockstep block & CFG induction) | `x64::validate_plain_isel` (`isel_validate*.honk`): injective vreg map, entry ABI, lockstep per-IR-inst slice check incl. `ReturnCall`, call clobbers/`returns_twice`, `StackCheck`, `vec_inst` | Direct `lower_plain` -> `validate_plain_isel` -> `ir::run == vc_run` (`l2_to_l3_isel`); `be/x64/isel_test.honk` (61,232 native runs) | Connecting `isel_validate*.honk` directly to `IselValidateSound.lean`; non-plain `isel_fold` beyond `commutes` |
| L2 -> L2 | `be/opt/*` + `be/x64/isel_fold` | `x64::commutes` soundness over bitwise/additive/overflow ops; `beopt::pure_op` and `x64::pure` exclude traps/memory/control (`opt_passes`) | None | Per-pass IR validators in `be/opt/` (completely bypassed at `-O0`) | `be/opt/test.honk` (139 cases); `verify/fuzz_diff.py` | Soundness proofs for `be/opt` validators (only relevant at `-O1`/`-O2`) |
| L0 -> L2 | `honki` -> `core` -> `be/lower` -> `be/ir` | Token bridge & `hval::{norm,shl,shr,add,sub,CK_*}` vs `ir`/`vcode_ops`/`lower::base_op` (`l0_to_l1_front`); `core::int_cast_safe` & `lower::int_cast_in_range` == `hval::fits` across all 64 pairs, `lower::int_cond`, `lower::arith_{wrap,ovf}_op`, `lower::index_oob_cond`, `lower::for_iter_reloads` (`l1_to_l2_lower`) | None | Validated semantic plans (`aggregate_pack`, `global_scalars`, `metadata`, `stride`, `pool_origin`) + `ir::verify` | 7-layer native suite `verify/test_layers.honk`; full acceptance suites (1,911 x64 `-O0` & 2,005 C `-O0` passing; 3 documented `## lag` items in `tests/baseline/honkc.txt`); `verify/fuzz_diff.py` | Full AST/CFG/memory/defer/effect lowering simulation for `tc`, `le`, `erase`, `bce`, `be/lower`, and `cg` |

## 4. Trusted computing base (TCB)

Current TCB includes:
* Reference semantics (`honki/`) and machine model (`machine/x64/`, cross-checked
  against host silicon via `machine/x64/evidence/gate.sh`).
* `honkc/proof/` VC generation, `bv_decide` Honk-to-CNF bit-blasting, and
  proof-by-evaluation (`driver/proof_eval_run.honk`). Lean 4 checks
  `honkc/proof/lean/HonkRup.lean` (RUP UNSAT checker soundness, bridged via
  `verify/prover_tests/test_rup_lean_bridge.honk`), `HonkCert.lean`, and the
  three CFG validator soundness models (`IselValidateSound.lean`,
  `RaCheckSound.lean`, `EmitValidateSound.lean`), NOT Honk-to-CNF lowering or
  the semantic correspondence between Honk validator code and the Lean models.
* Unproved L0 -> L2 lowering passes (`tc`, `le`, `erase`, `bce`, `be/lower`,
  `cg`) and the 3 documented `## lag` tests in `tests/baseline/honkc.txt`
  (`check_unwind_defer_double_unwind_abort_ok`, `funval_check_handled_at_passer_ok`,
  `ragged_and_var_array_literals_ok`).

## 5. Continuous falsification

Every unproved boundary is continuously falsified by `verify/fuzz_diff.py`
comparing `honki` against `honkc` C (`-O0/-O2`), `honkc --backend ir`
(`-O0/-O2`), and `honkc --backend x64` (`-O0/-O1/-O2`) on adversarial
regression programs and seeded random Honk programs (checked casts incl.
`u64 as i64`, overflow, division, `defer` + `become` + `return from`, `for`-loop
fixed/limited/slice/rebind reload & OOB, `agg_eq` LHS snapshot, elementwise
overflow atomicity, `with` handlers, floats, multi-return, and >=14 params).

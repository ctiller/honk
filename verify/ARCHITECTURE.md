# Verifying `honkc` against `honki`

Compiler verification, compile-time translation validation, Lean 4 certificate
checking, and differential fuzzing of `honkc` (at `-O0` and `--trust=verified`)
against `honki` (targets §5.1, §5.3).

## 1. Refinement target & hardened `-O0` / `--trust=verified` pipeline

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

At `-O0` or under `--trust=verified`, `honkc` runs ZERO unverified passes:
* All 6 optional front-end and semantic plan passes (`PASS_FRONT_OPT`,
  `PASS_AGGREGATE_PACK`, `PASS_GLOBAL_SCALARS`, `PASS_METADATA_REUSE`,
  `PASS_STRIDE_REUSE`, `PASS_POOL_ORIGIN`) are marked `PassStatus.Unverified`
  (`stage_passes.honk`) and skipped.
* `level_allows` is `false` (`stage_ir_opt.honk`) and `keep_checks` is `true`
  (`be/lower/ops.honk`), so no BCE or `nobc` check elision runs (including
  float-to-int casts).
* All 39 `be/opt` IR optimization passes are marked `Status.Unverified`
  (`be/opt/opt.honk`) and skipped (`stage_ir_opt.honk`).
* On `--backend x64`, `Alloc.SpillPlain` is ALWAYS selected (`stage_x64.honk`):
  `be/lower` -> `lower::validate_plain_lower` -> `ir::verify` -> `lower_plain`
  -> `x64::validate_plain_isel` -> `x64::alloc_spill` -> `ra::check`
  -> `x64::emit` -> `x64::validate_plain_emit`.
* `--verify-cert=<path>` exports the real per-function compilation witness from
  the `-O0` compilation directly as a Lean 4 module checked against
  `verify/lean/EndToEndRefinement.lean`.

## 2. Anti-vacuity invariants (enforced by `verify/proofs/gate.sh`)

1. **Pass-mutation golden rule**: every proof module covering a compiler pass
   has negative tamper test(s) in `verify/proofs/gate.sh` that inject a real
   miscompile into `honkc/...` in an isolated temp workspace copy and assert
   that the corresponding proof or self-test fails (44/44 real compiler mutations killed).
2. **Zero vacuous hypotheses**: no theorem assumes `outcome_refines` across
   layers as a `requires` precondition, and no proof module imports another
   proof module (no double-counted obligations). `verify/proofs/outcome_algebra.honk`
   proves only reflexivity and transitivity of abstract `Outcome` values.
3. **Zero shadow copies**: proofs invoke the real functions in `honki/`,
   `honkc/`, and `machine/x64/` directly.
4. **Honest scope accounting**: universal symbolic proofs (`bv_decide`),
   machine-checked Lean 4 inductive CFG proofs + exported compilation witness
   checking, per-compilation translation validators, closed proof-by-evaluation
   checks, and differential tests are tracked separately below.

## 3. Layer status and proof architecture

| Layer | Boundary | Universal symbolic proofs (Honk `bv_decide`) | Machine-checked Lean 4 proofs | Per-compilation validator (`-O0` / `--trust=verified`) | Closed eval & differential | Remaining TCB / gap |
|---|---|---|---|---|---|---|
| L0 -> L5 | End-to-end `-O0` composition | Per-layer cores below | `verify/lean/EndToEndRefinement.lean` (`end_to_end_o0_refinement` composing all 4 layer theorems + `certCheck_sound` checking real `--verify-cert` exports) | All 4 validators below run unconditionally on every `-O0` / `--trust=verified` x64 build | `verify/test_layers.honk` (20 programs across L0..L5); `honkc test --backend x64 -O0` (1,926 passed, 1 baseline failure, 0 unsupported, 9 rejected); `verify/fuzz_diff.py` | Mechanized correspondence between `.honk` validator source and Lean models |
| L4 -> L5 | `be/x64/{x64_enc,x64_sse,x64_vec,emit*,emit_validate*}` -> `machine/x64` | REX/ModRM/SIB/opcode/disp/imm/cond/flags/wty/SSE/fcmp/frame-layout & `emit_validate_{dec,arith,float,vec}` tables (`l4_to_l5_{enc,sse,frame}`) | `verify/lean/EmitValidateSound.lean` (`emit_validate_cfg_sound`: arbitrary CFG & fuel induction) | `x64::validate_plain_emit` (`emit_validate*.honk`): frame alignment, prologue slot zeroing (`pcur == first_body_at`), pool, fixups/relocs/traps, lockstep edit & exhaustive byte decoding of all 52 `MOp`s (0 wildcards; 12 fused ops rejected) | `emit` + `link_obj` + `x64m` vs `vc_run`/`ir::run` incl. large prologue zeroing, all arith/bits/float/tailcall/BrTable/hidden-ret (`l4_to_l5_emit_sim`); silicon witness tapes (`machine/x64/evidence/`) | Connecting `emit_validate*.honk` to `EmitValidateSound.lean`; ELF linker & C runtime stubs |
| L3 -> L4 | `be/x64/isel_spill` / `be/ra` -> `vcode_interp` | `ra::check` transition, constraint, `fixed_cons_valid`, `def_clobber_ok` (`EarlyDef`), `rt_slot_owner_ok` (`returns_twice`), & callee-saved cores (`l3_to_l4_ra_check`) | `verify/lean/RaCheckSound.lean` (`ra_check_cfg_sound`: arbitrary CFG fixpoint & fuel induction) | `ra::check` enforced on ALL allocators (`Ra`, `Ion`, `Spill`, `SpillPlain`) incl. duplicate `callee_saved` & `returns_twice` slot isolation | Direct `alloc_spill` -> `ra::check` -> `vc_run(L3) == vc_run(L4)` incl. 16- and 18-param loops (`l3_to_l4_ra_check`); `be/ra/test.honk` (47,251 checks) | Connecting `be/ra/check.honk` to `RaCheckSound.lean`; multi-frame call-stack induction |
| L2 -> L3 | `be/x64/isel*` (`lower_plain`) -> `vcode_interp` | Scalar ALU/icmp/shift/rot/minmax/iabs/ovf/ext/type/class/size + `isel_validate` rule tables (`l2_to_l3_isel`) | `verify/lean/IselValidateSound.lean` (`isel_validate_cfg_sound`: lockstep block & CFG induction) | `x64::validate_plain_isel` (`isel_validate*.honk`): `vc.slots`/`slot_init` bijection, injective vreg map, exact ABI/`InsnKind`/`Reuse`/`EarlyDef`/`Reg`/`m.ty` checks over all scalar + vector + call/tailcall ops | Direct `lower_plain` -> `validate_plain_isel` -> `ir::run == vc_run` (`l2_to_l3_isel`); `be/x64/isel_test.honk` (61,400 native outcomes) | Connecting `isel_validate*.honk` to `IselValidateSound.lean`; non-plain `isel_fold` beyond `commutes` |
| L2 -> L2 | `be/opt/*` + `be/x64/isel_fold` | `x64::commutes` soundness; `beopt::pure_op` and `x64::pure` exclude traps/memory/control (`opt_passes`) | None (bypassed at `-O0` & `--trust=verified`) | All 39 `be/opt` passes marked `Status.Unverified`; skipped at `-O0` and `--trust=verified` | `be/opt/test.honk` (142 cases incl. `verified.clif` verifying 0 rewrites); `verify/fuzz_diff.py` | Machine-checked soundness proofs for `be/opt` passes (only used under `-O1`/`-O2 --trust=unverified`) |
| L0 -> L2 | `honki` -> `core` -> `be/lower` -> `be/ir` | Token bridge, `hval::{norm,shl,shr,add,sub,unsigned,cmp,fits,CK_*}`, `p0_lex::int_lit_is_uns`, `core::int_cast_safe`, `rel::rel_fits_for_stack`, `place2_2::can_scalar_fill`, and all `validate_ops.honk` `lv_*` cores (`l0_to_l1_front`, `l1_to_l2_lower`) | `verify/lean/LowerValidateSound.lean` (`lower_validate_cfg_sound`: arbitrary CFG/AST check-preservation induction) | `lower::validate_plain_lower` (`be/lower/validate*.honk`): `keep_checks == true`, 0 unverified plans, injective `FnSpec -> ir::Func` bijection + signature re-derivation, `gs_init_globals`/`gs_main` entry calls, layout & per-AST-node check/op validation via `Inst.node` | `verify/test_layers.honk`; runnable pass self-tests (`verify/prover_tests/test_{ensures_become,cg_cthunk,lower_arr_resize}.honk`); full acceptance suite (1,926 x64 `-O0` passing, 1 baseline failure, 0 unsupported, 9 rejected); `verify/fuzz_diff.py` | Full mechanized semantics of `front`, `le`, `tc`, aggregate/memory/effect lowering, and `cg` |

## 4. Trusted computing base (TCB)

Current TCB includes:
* Reference semantics (`honki/`) and machine model (`machine/x64/`, cross-checked
  against host silicon via `machine/x64/evidence/gate.sh`).
* `honkc/proof/` VC generation, `bv_decide` Honk-to-CNF bit-blasting, and
  proof-by-evaluation (`driver/proof_eval_run.honk`). Lean 4 checks
  `honkc/proof/lean/HonkRup.lean` (bridged via `test_rup_lean_bridge.honk`),
  `HonkCert.lean`, the 4 layer soundness proofs (`LowerValidateSound`,
  `IselValidateSound`, `RaCheckSound`, `EmitValidateSound`), their composition
  (`EndToEndRefinement.lean`), and real exported `-O0` certificates
  (`--verify-cert`), NOT Honk-to-CNF lowering or the correspondence between
  `.honk` validator implementations and the Lean models.
* Front-end `parse`/`le`/`tc`, ELF linker & C runtime stubs (`crates/honk0/src/runtime/`),
  and the pre-existing front-end baseline cases in `tests/baseline/honkc.txt`.

## 5. Continuous falsification

`verify/fuzz_diff.py` continuously compares `honki` against `honkc` C (`-O0/-O2`),
`honkc --backend ir` (`-O0/-O2`), and `honkc --backend x64` (`-O0/-O1/-O2`) on
adversarial cases (`verify/fuzz_cases.py`) and seeded random Honk programs
covering checked int & float->int casts, overflow, division, `defer` + `become`
+ `return from` + `with Check`/`with Abort`, ADTs, varints, relative references,
function values, generics, `format`, `for`-loop reloads, `agg_eq` LHS snapshots,
elementwise overflow atomicity, floats, multi-return, and >=14 params.

/-
  Inductive CFG & Byte-Stream Soundness Proof for `x64::validate_plain_emit`
  (`honkc/be/x64/emit_validate.honk`, `emit_validate_ops.honk`).

  Bridges the L4 -> L5 CFG induction gap that straight-line SMT (`bv_decide`)
  cannot express: given
    (1) Frame geometry + SysV 16-byte stack alignment + disjoint spill/slot
        regions (discharged universally by `verify/proofs/l4_to_l5_frame.honk`),
    (2) Exact block-entry / edge-block / trap-stub offset map `blkAt : BlockId -> PC`
        and verified fixup/branch targets (`ev_check_fixups_relocs_traps`),
    (3) Per-edit and per-MInst local byte simulation against the x86-64 machine
        model `x64m` (discharged per encoder by `l4_to_l5_enc.honk`,
        `l4_to_l5_sse.honk`, and `l4_to_l5_emit_sim.honk`),
  we prove by induction on execution fuel (arbitrary loop iterations / arbitrary
  CFG trace lengths) that executing the emitted machine-code byte stream from
  `blkAt entry` produces the EXACT same outcome (`ret`, `trap`, or `timeout`) as
  L4 VCode execution (`vcode_interp`).

  Self-contained: zero external imports, zero proof holes, zero custom axioms.
-/

namespace EmitValidateSound

abbrev PC := Nat
abbrev BlockId := Nat
abbrev Loc := Nat
abbrev Word := Nat
abbrev Mem := Nat → Word

/-- Abstract L4 physical state (physical regs + spill slots + heap/stack memory). -/
structure State4 where
  locs : Loc → Word
  mem : Mem

/-- Abstract L5 machine state (program counter + machine registers + machine memory). -/
structure State5 where
  pc : PC
  regs : Loc → Word
  mem : Mem

/-- State relation at a block/instruction boundary `at`:
    L5's `pc` is `at`, and its frame/registers/memory agree with L4 via a
    disjoint frame projection `proj`. -/
def RelAt (proj : State5 → State4) (atPc : PC) (s4 : State4) (s5 : State5) : Prop :=
  s5.pc = atPc ∧ proj s5 = s4

/-- Step outcome for straight-line edits/instructions: ok or trap(code, mem). -/
inductive StepRes (S : Type) where
  | ok (s : S)
  | trap (code : Nat) (mem : Mem)

/-- Whole-function outcome at L4 and L5. -/
inductive Outcome where
  | ret (val : Word) (mem : Mem)
  | trap (code : Nat) (mem : Mem)
  | timeout

/-- An L4 step item (pre-edits + MInst + post-edits) paired with its emitted
    byte range `[lo, hi)` recorded by `c.notes`. -/
structure EmittedStep (S4 : Type) where
  exec4 : S4 → StepRes S4
  lo : PC
  hi : PC

/-- L4 block terminator after the block's body completes. -/
inductive Term4 where
  | ret (loc : Loc)
  | trap (code : Nat)
  | jump (to : BlockId) (edgePc : PC) (execEdge : State4 → State4)
  | brif (condLoc : Loc)
         (tBlk : BlockId) (tEdgePc : PC) (execT : State4 → State4)
         (fBlk : BlockId) (fEdgePc : PC) (execF : State4 → State4)

structure Block4 where
  steps : List (EmittedStep State4)
  term : Term4

/-- Sequential execution of L4 step items in a block body. -/
def execBody4 : List (EmittedStep State4) → State4 → StepRes State4
  | [], s4 => StepRes.ok s4
  | st :: rest, s4 =>
    match st.exec4 s4 with
    | StepRes.trap c m => StepRes.trap c m
    | StepRes.ok s4' => execBody4 rest s4'

/-- Abstract L5 byte-slice execution from `lo` to `hi`: runs the machine code
    in `[lo, hi)` (straight-line edits or a single MInst) to either `ok s5'` at
    `pc = hi`, or a `ud2` trap at a registered `TrapSite`. -/
abbrev ExecSlice5 := PC → PC → State5 → StepRes State5

/-- Lockstep body-range validation (mirrors `validate_plain_emit`'s monotonic
    `c.notes` walk: every step starts where the previous ended and simulates its
    L4 step). -/
def BodyEmitted (proj : State5 → State4) (exec5 : ExecSlice5) :
    PC → PC → List (EmittedStep State4) → Prop
  | cur, endPc, [] => cur = endPc
  | cur, endPc, st :: rest =>
    st.lo = cur ∧
    (∀ s4 s5, RelAt proj st.lo s4 s5 →
      match st.exec4 s4, exec5 st.lo st.hi s5 with
      | StepRes.ok s4', StepRes.ok s5' => RelAt proj st.hi s4' s5'
      | StepRes.trap c4 m4, StepRes.trap c5 m5 => c4 = c5 ∧ m4 = m5
      | _, _ => False) ∧
    BodyEmitted proj exec5 st.hi endPc rest

/-- Sequentially execute the L5 slices of a block body. -/
def execBody5 (exec5 : ExecSlice5) : List (EmittedStep State4) → State5 → StepRes State5
  | [], s5 => StepRes.ok s5
  | st :: rest, s5 =>
    match exec5 st.lo st.hi s5 with
    | StepRes.trap c m => StepRes.trap c m
    | StepRes.ok s5' => execBody5 exec5 rest s5'

theorem bodyEmitted_sound {proj : State5 → State4} {exec5 : ExecSlice5}
    {cur endPc : PC} {steps : List (EmittedStep State4)}
    (hb : BodyEmitted proj exec5 cur endPc steps)
    {s4 : State4} {s5 : State5} (hr : RelAt proj cur s4 s5) :
    match execBody4 steps s4, execBody5 exec5 steps s5 with
    | StepRes.ok s4', StepRes.ok s5' => RelAt proj endPc s4' s5'
    | StepRes.trap c4 m4, StepRes.trap c5 m5 => c4 = c5 ∧ m4 = m5
    | _, _ => False := by
  induction steps generalizing cur s4 s5 with
  | nil =>
    dsimp [BodyEmitted] at hb
    subst hb
    exact hr
  | cons st rest ih =>
    rcases hb with ⟨hlo, hstep, hrest⟩
    subst hlo
    have hs := hstep s4 s5 hr
    unfold execBody4 execBody5
    cases h4 : st.exec4 s4 <;> cases h5 : exec5 st.lo st.hi s5 <;> rw [h4, h5] at hs
    · exact ih hrest hs
    · exact False.elim hs
    · exact False.elim hs
    · exact hs

/-- Terminator & edge-block emission outcome at L5. -/
inductive TermStep5 where
  | ret (val : Word) (mem : Mem)
  | trap (code : Nat) (mem : Mem)
  | branch (nextBlk : BlockId) (s5' : State5)

/-- L5 terminator + edge-block execution at the end of block `b`. -/
abbrev ExecTerm5 := BlockId → State5 → TermStep5

/-- Validated terminator emission (mirrors `ev_check_inst` for `Ret`, `Trap`,
    `Jump`, `Brif`, plus `NOTE_EDGE` / `NOTE_EDGE_EDIT` + tail `jmp` checks). -/
def TermEmitted (proj : State5 → State4) (blkAt : BlockId → PC)
    (execTerm5 : ExecTerm5) (b : BlockId) (termPc : PC) (t : Term4) : Prop :=
  ∀ s4 s5, RelAt proj termPc s4 s5 →
    match t with
    | Term4.ret loc =>
      execTerm5 b s5 = TermStep5.ret (s4.locs loc) s4.mem
    | Term4.trap code =>
      execTerm5 b s5 = TermStep5.trap code s4.mem
    | Term4.jump to _ execEdge =>
      ∃ s5', execTerm5 b s5 = TermStep5.branch to s5' ∧
        RelAt proj (blkAt to) (execEdge s4) s5'
    | Term4.brif condLoc tBlk _ execT fBlk _ execF =>
      if s4.locs condLoc != 0 then
        ∃ s5', execTerm5 b s5 = TermStep5.branch tBlk s5' ∧
          RelAt proj (blkAt tBlk) (execT s4) s5'
      else
        ∃ s5', execTerm5 b s5 = TermStep5.branch fBlk s5' ∧
          RelAt proj (blkAt fBlk) (execF s4) s5'

/-- Whole-CFG fuel-indexed execution of L4. -/
def runL4 (cfg : BlockId → Block4) : Nat → BlockId → State4 → Outcome
  | 0, _, _ => Outcome.timeout
  | fuel + 1, b, s4 =>
    match execBody4 (cfg b).steps s4 with
    | StepRes.trap c m => Outcome.trap c m
    | StepRes.ok s4' =>
      match (cfg b).term with
      | Term4.ret loc => Outcome.ret (s4'.locs loc) s4'.mem
      | Term4.trap code => Outcome.trap code s4'.mem
      | Term4.jump to _ execEdge => runL4 cfg fuel to (execEdge s4')
      | Term4.brif condLoc tb _ execT fb _ execF =>
        if s4'.locs condLoc != 0 then runL4 cfg fuel tb (execT s4')
        else runL4 cfg fuel fb (execF s4')

/-- Whole-CFG fuel-indexed execution of L5 machine code. -/
def runL5 (cfg : BlockId → Block4) (exec5 : ExecSlice5) (execTerm5 : ExecTerm5) :
    Nat → BlockId → State5 → Outcome
  | 0, _, _ => Outcome.timeout
  | fuel + 1, b, s5 =>
    match execBody5 exec5 (cfg b).steps s5 with
    | StepRes.trap c m => Outcome.trap c m
    | StepRes.ok s5' =>
      match execTerm5 b s5' with
      | TermStep5.ret v m => Outcome.ret v m
      | TermStep5.trap c m => Outcome.trap c m
      | TermStep5.branch to s5'' => runL5 cfg exec5 execTerm5 fuel to s5''

/-- Whole-function emission validation judgment (`validate_plain_emit` passes). -/
def EmitValid (proj : State5 → State4) (cfg : BlockId → Block4)
    (blkAt : BlockId → PC) (termAt : BlockId → PC)
    (exec5 : ExecSlice5) (execTerm5 : ExecTerm5) : Prop :=
  ∀ b,
    BodyEmitted proj exec5 (blkAt b) (termAt b) (cfg b).steps ∧
    TermEmitted proj blkAt execTerm5 b (termAt b) (cfg b).term

/-- Main Inductive Soundness Theorem for `x64::validate_plain_emit`:
    For ANY CFG `cfg`, ANY validated block layout `(blkAt, termAt)`, ANY fuel
    bound `fuel`, and ANY starting block `b` whose initial L5 state satisfies
    `RelAt proj (blkAt b) s4 s5` (established by validated prologue), L5 machine
    execution produces the EXACT same outcome as L4 VCode execution! -/
theorem emit_validate_cfg_sound
    {proj : State5 → State4} {cfg : BlockId → Block4}
    {blkAt termAt : BlockId → PC}
    {exec5 : ExecSlice5} {execTerm5 : ExecTerm5}
    (hval : EmitValid proj cfg blkAt termAt exec5 execTerm5) :
    ∀ fuel b s4 s5, RelAt proj (blkAt b) s4 s5 →
      runL5 cfg exec5 execTerm5 fuel b s5 = runL4 cfg fuel b s4 := by
  intro fuel
  induction fuel with
  | zero =>
    intro b s4 s5 _
    rfl
  | succ fuel ih =>
    intro b s4 s5 hr
    rcases hval b with ⟨hbody, hterm⟩
    have hbs := bodyEmitted_sound hbody hr
    unfold runL5 runL4
    cases h4 : execBody4 (cfg b).steps s4 <;>
      cases h5 : execBody5 exec5 (cfg b).steps s5 <;> rw [h4, h5] at hbs
    · -- both ok
      rename_i s4' s5'
      have ht := hterm s4' s5' hbs
      cases hterm4 : (cfg b).term with
      | ret loc =>
        rw [hterm4] at ht
        dsimp only
        rw [ht]
      | trap code =>
        rw [hterm4] at ht
        dsimp only
        rw [ht]
      | jump to edgePc execEdge =>
        rw [hterm4] at ht
        rcases ht with ⟨s5'', hbr, hrel'⟩
        dsimp only
        rw [hbr]
        exact ih to (execEdge s4') s5'' hrel'
      | brif condLoc tb tEdge execT fb fEdge execF =>
        rw [hterm4] at ht
        dsimp only
        by_cases hc : (s4'.locs condLoc != 0) = true
        · simp only [hc, ite_true] at ht ⊢
          rcases ht with ⟨s5'', hbr, hrel'⟩
          rw [hbr]
          exact ih tb (execT s4') s5'' hrel'
        · simp only [hc] at ht ⊢
          rcases ht with ⟨s5'', hbr, hrel'⟩
          rw [hbr]
          exact ih fb (execF s4') s5'' hrel'
    · exact False.elim hbs
    · exact False.elim hbs
    · -- both trap
      rcases hbs with ⟨hc, hm⟩
      simp [hc, hm]

end EmitValidateSound

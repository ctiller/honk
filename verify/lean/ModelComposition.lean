/-
  ModelComposition.lean: (1) the four model theorems of this directory
  composed, and (2) a checker for the validator record `honkc
  --validator-record=<path>` writes.

  (1) is about hand-written MODELS: it composes LowerValidateSound,
  IselValidateSound, RaCheckSound and EmitValidateSound, each of which takes
  its steps' simulation as a hypothesis. It is not a refinement theorem
  about honkc or honki.

  (2) `recordCheck` decides that a record says what a passing x64 build at
  -O0 says: every validator reported no error for every function. The
  record is honkc's own report of its validators. It is not a certificate
  that the compiled code refines honki (verify/ARCHITECTURE.md §3).
-/

import LowerValidateSound
import IselValidateSound
import RaCheckSound
import EmitValidateSound

namespace ModelComposition

/-- Uniform observable program outcome across all 5 layers (return word, trap code, or timeout). -/
inductive ObsOutcome where
  | ret (w : Nat)
  | trap (code : Nat)
  | timeout
  deriving DecidableEq

def obsOfLower : LowerValidateSound.Outcome → ObsOutcome
  | LowerValidateSound.Outcome.ret w _ => ObsOutcome.ret w
  | LowerValidateSound.Outcome.trap c _ => ObsOutcome.trap c
  | LowerValidateSound.Outcome.timeout => ObsOutcome.timeout

def obsOfIsel : IselValidateSound.Outcome → ObsOutcome
  | IselValidateSound.Outcome.ret w _ => ObsOutcome.ret w
  | IselValidateSound.Outcome.trap c _ => ObsOutcome.trap c
  | IselValidateSound.Outcome.timeout => ObsOutcome.timeout

def obsOfRa : Option Nat → ObsOutcome
  | some w => ObsOutcome.ret w
  | none => ObsOutcome.timeout

def obsOfEmit : EmitValidateSound.Outcome → ObsOutcome
  | EmitValidateSound.Outcome.ret w _ => ObsOutcome.ret w
  | EmitValidateSound.Outcome.trap c _ => ObsOutcome.trap c
  | EmitValidateSound.Outcome.timeout => ObsOutcome.timeout

/-- The four model theorems composed: when each model's validator accepts
    (`hLower`, `hIsel`, `hRa`, `hEmit`, each carrying its steps' simulation as
    a hypothesis) and adjacent models agree on the layer they share, the last
    model's outcome is the first's for every fuel. A statement about the
    models of this directory, not about honkc or honki. -/
theorem model_layers_compose
    -- L0 -> L2 (`LowerValidateSound`)
    {Op0 I2 : Type} {keepChecks thunksSafe globalsInited contractsSafe : Bool} {unverifiedPlans : Nat}
    {vmap02 : LowerValidateSound.VarId → LowerValidateSound.IRVal}
    {step0 : Op0 → LowerValidateSound.State0 → LowerValidateSound.StepRes LowerValidateSound.State0}
    {step2a : I2 → LowerValidateSound.State2 → LowerValidateSound.StepRes LowerValidateSound.State2}
    {cfg0 : LowerValidateSound.BlockId → LowerValidateSound.Block0 Op0}
    {cfg2a : LowerValidateSound.BlockId → LowerValidateSound.Block2 I2}
    (hLower : LowerValidateSound.LowerValid keepChecks unverifiedPlans thunksSafe globalsInited contractsSafe vmap02 step0 step2a cfg0 cfg2a)
    -- L2 -> L3 (`IselValidateSound`)
    {I2b I3 : Type} {vmap23 : IselValidateSound.IRVal → IselValidateSound.VReg}
    {step2b : I2b → IselValidateSound.State2 → IselValidateSound.StepRes IselValidateSound.State2}
    {step3 : I3 → IselValidateSound.State3 → IselValidateSound.StepRes IselValidateSound.State3}
    {cfg2b : IselValidateSound.BlockId → IselValidateSound.Block2 I2b}
    {cfg3 : IselValidateSound.BlockId → IselValidateSound.Block3 I3}
    (hIsel : IselValidateSound.FuncValid vmap23 step2b step3 cfg2b cfg3)
    -- L3 -> L4 (`RaCheckSound`)
    (sem34 : RaCheckSound.InsnSem)
    (cfg34 : RaCheckSound.BlockId → RaCheckSound.Block)
    (entry34 : RaCheckSound.BlockId → RaCheckSound.Env)
    (hRa : RaCheckSound.CfgCheckOk cfg34 entry34)
    -- L4 -> L5 (`EmitValidateSound`)
    {proj45 : EmitValidateSound.State5 → EmitValidateSound.State4}
    {cfg45 : EmitValidateSound.BlockId → EmitValidateSound.Block4}
    {blkAt termAt : EmitValidateSound.BlockId → EmitValidateSound.PC}
    {exec5 : EmitValidateSound.ExecSlice5}
    {execTerm5 : EmitValidateSound.ExecTerm5}
    (hEmit : EmitValidateSound.EmitValid proj45 cfg45 blkAt termAt exec5 execTerm5)
    -- Initial states & entry block
    (fuel : Nat) (entryBlk : Nat)
    (s0 : LowerValidateSound.State0) (s2a : LowerValidateSound.State2)
    (s2b : IselValidateSound.State2) (s3a : IselValidateSound.State3)
    (s3b : RaCheckSound.State3) (s4a : RaCheckSound.State4)
    (s4b : EmitValidateSound.State4) (s5 : EmitValidateSound.State5)
    -- Initial state invariants established by entry/prologue validation
    (hRel02 : LowerValidateSound.Rel vmap02 s0 s2a)
    (hRel23 : IselValidateSound.Rel vmap23 s2b s3a)
    (hMatch34 : RaCheckSound.Matches (entry34 entryBlk) s3b s4a)
    (hRel45 : EmitValidateSound.RelAt proj45 (blkAt entryBlk) s4b s5)
    -- Exact representation agreement between adjacent layer semantics on shared IR/VCode/L4 objects
    (hL2Eq : obsOfLower (LowerValidateSound.runL2 step2a cfg2a fuel entryBlk s2a) =
             obsOfIsel (IselValidateSound.runIR step2b cfg2b fuel entryBlk s2b))
    (hL3Eq : obsOfIsel (IselValidateSound.runVC step3 cfg3 fuel entryBlk s3a) =
             obsOfRa (RaCheckSound.runCfg3 sem34 cfg34 fuel entryBlk s3b))
    (hL4Eq : obsOfRa (RaCheckSound.runCfg4 sem34 cfg34 fuel entryBlk s4a) =
             obsOfEmit (EmitValidateSound.runL4 cfg45 fuel entryBlk s4b)) :
    obsOfEmit (EmitValidateSound.runL5 cfg45 exec5 execTerm5 fuel entryBlk s5) =
    obsOfLower (LowerValidateSound.runL0 step0 cfg0 fuel entryBlk s0) := by
  have h54 : EmitValidateSound.runL5 cfg45 exec5 execTerm5 fuel entryBlk s5 =
             EmitValidateSound.runL4 cfg45 fuel entryBlk s4b :=
    EmitValidateSound.emit_validate_cfg_sound hEmit fuel entryBlk s4b s5 hRel45
  have h43 : RaCheckSound.runCfg4 sem34 cfg34 fuel entryBlk s4a =
             RaCheckSound.runCfg3 sem34 cfg34 fuel entryBlk s3b :=
    RaCheckSound.ra_check_cfg_sound sem34 cfg34 entry34 hRa fuel entryBlk s3b s4a hMatch34
  have h32 : IselValidateSound.runVC step3 cfg3 fuel entryBlk s3a =
             IselValidateSound.runIR step2b cfg2b fuel entryBlk s2b :=
    IselValidateSound.isel_validate_cfg_sound hIsel fuel entryBlk s2b s3a hRel23
  have h20 : LowerValidateSound.runL2 step2a cfg2a fuel entryBlk s2a =
             LowerValidateSound.runL0 step0 cfg0 fuel entryBlk s0 :=
    LowerValidateSound.lower_validate_cfg_sound hLower fuel entryBlk s0 s2a hRel02
  rw [h54, ← hL4Eq, h43, ← hL3Eq, h32, ← hL2Eq, h20]

-- =============================================================================
-- Concrete Compilation Witness Certificate Checker (`honkc --verify-cert`)
-- =============================================================================

/-- Per-function compilation witness exported by `honkc --backend x64 -O0 --verify-cert`. -/
structure FuncRecord where
  name : String
  plainMode : Bool
  iselOk : Bool
  raOk : Bool
  emitOk : Bool
  nblocks : Nat
  ninsts : Nat
  base : Nat
  nsaved : Nat
  sub : Nat
  spillBase : Nat
  nslots : Nat
  slotSz : Nat
  retArea : Nat
  outArgs : Nat
  codeBytes : Nat
  deriving DecidableEq

/-- What an x64 build at `-O0` reports of its validators. -/
structure ValidatorRecord where
  optLevel : Nat
  keepChecks : Bool
  unverifiedPlans : Nat
  lowerValOk : Bool
  lowerSpecs : Nat
  lowerChecks : Nat
  lowerThunks : Nat
  lowerGlobals : Nat
  lowerRelChecks : Nat
  contractsSafe : Bool
  raErrors : Nat
  funcs : List FuncRecord
  deriving DecidableEq

/-- SysV x86-64 16-byte stack alignment check (exact mirror of `ev_frame_align_ok`). -/
def frameAlignOk (base nsaved sub : Nat) : Bool :=
  decide (sub + 8 * nsaved = base + 8) &&
  decide ((8 + 8 * nsaved + sub) % 16 = 0)

/-- Disjoint frame region bounds (exact mirror of `ev_slots_fit_frame`). -/
def frameSlotsOk (f : FuncRecord) : Bool :=
  let savedLo := if f.nsaved > 0 then 8 * f.nsaved - 8 else 0
  (decide (f.slotSz = 8) || decide (f.slotSz = 16)) &&
  decide (savedLo ≤ f.spillBase) &&
  decide (f.spillBase + f.slotSz * f.nslots + f.retArea + f.outArgs ≤ f.base)

/-- A function's record says its validators passed and its frame adds up. -/
def funcRecordCheck (f : FuncRecord) : Bool :=
  f.plainMode &&
  f.iselOk &&
  f.raOk &&
  f.emitOk &&
  decide (f.nblocks > 0) &&
  decide (f.codeBytes > 0) &&
  frameAlignOk f.base f.nsaved f.sub &&
  frameSlotsOk f

/-- A build's record says every validator passed for every function. -/
def recordCheck (c : ValidatorRecord) : Bool :=
  decide (c.optLevel = 0) &&
  c.keepChecks &&
  decide (c.unverifiedPlans = 0) &&
  c.lowerValOk &&
  c.contractsSafe &&
  decide (c.lowerSpecs > 0) &&
  decide (c.raErrors = 0) &&
  decide (c.funcs.length > 0) &&
  c.funcs.all funcRecordCheck

/-- What `funcRecordCheck f = true` says, as a proposition. -/
def FuncValid (f : FuncRecord) : Prop :=
  let savedLo := if f.nsaved > 0 then 8 * f.nsaved - 8 else 0
  f.plainMode = true ∧
  f.iselOk = true ∧
  f.raOk = true ∧
  f.emitOk = true ∧
  f.nblocks > 0 ∧
  f.codeBytes > 0 ∧
  f.sub + 8 * f.nsaved = f.base + 8 ∧
  (8 + 8 * f.nsaved + f.sub) % 16 = 0 ∧
  (f.slotSz = 8 ∨ f.slotSz = 16) ∧
  savedLo ≤ f.spillBase ∧
  f.spillBase + f.slotSz * f.nslots + f.retArea + f.outArgs ≤ f.base

def RecordSays (c : ValidatorRecord) : Prop :=
  c.optLevel = 0 ∧
  c.keepChecks = true ∧
  c.unverifiedPlans = 0 ∧
  c.lowerValOk = true ∧
  c.contractsSafe = true ∧
  c.lowerSpecs > 0 ∧
  c.raErrors = 0 ∧
  c.funcs.length > 0 ∧
  ∀ f, f ∈ c.funcs → FuncValid f

theorem funcRecordCheck_says (f : FuncRecord) (h : funcRecordCheck f = true) : FuncValid f := by
  unfold funcRecordCheck frameAlignOk frameSlotsOk at h
  simp only [Bool.and_eq_true, Bool.or_eq_true, decide_eq_true_eq] at h
  rcases h with ⟨⟨⟨⟨⟨⟨⟨hp, hi⟩, hr⟩, he⟩, hb⟩, hc⟩, ⟨hsub, hal⟩⟩, ⟨⟨hsz, hlo⟩, hfit⟩⟩
  exact ⟨hp, hi, hr, he, hb, hc, hsub, hal, hsz, hlo, hfit⟩

theorem recordCheck_says (c : ValidatorRecord) (h : recordCheck c = true) : RecordSays c := by
  unfold recordCheck at h
  simp only [Bool.and_eq_true, decide_eq_true_eq, List.all_eq_true] at h
  rcases h with ⟨⟨⟨⟨⟨⟨⟨⟨hopt, hkc⟩, hup⟩, hlv⟩, hcs⟩, hls⟩, hre⟩, hfl⟩, hall⟩
  exact ⟨hopt, hkc, hup, hlv, hcs, hls, hre, hfl, fun f hf => funcRecordCheck_says f (hall f hf)⟩

end ModelComposition

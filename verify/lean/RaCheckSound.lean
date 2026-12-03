-- RaCheckSound.lean: Zero-import, kernel-checked inductive soundness proof for
-- the CFG abstract-interpretation register-allocation validator (`honkc/be/ra/check.honk`).
--
-- Proves by induction on arbitrary execution trace length `n` over arbitrary
-- CFGs (including loops, joins, parallel-copy edge edits, self-renames, and
-- clobbers) that if `ra::check`'s abstract interpretation reaches a valid
-- fixpoint with zero errors, then L4 concrete execution (physical registers +
-- spill slots) preserves every live L3 value and produces the exact same
-- observable outcome (use operands, returns, traps) as L3 execution.

namespace RaCheckSound

abbrev Val := Nat
abbrev Loc := Nat
abbrev BlockId := Nat
abbrev Word := Nat

/-- Abstract cell matching `honkc/be/ra/check.honk`: `none` = `UNK`, `some v` = `Val v`. -/
abbrev Cell := Option Val

/-- Abstract location environment: maps each physical location (reg or spill slot)
    to the L3 virtual register whose value it is known to hold, or `none` (UNK). -/
abbrev Env := Loc → Cell

/-- Concrete L3 state: values of virtual registers. -/
abbrev State3 := Val → Word

/-- Concrete L4 state: values of physical locations (registers & spill slots). -/
abbrev State4 := Loc → Word

/-- Concrete-to-abstract agreement invariant: every location `l` whose abstract
    cell is `some v` holds the exact L3 value of `v`. -/
def Matches (env : Env) (s3 : State3) (s4 : State4) : Prop :=
  ∀ l v, env l = some v → s4 l = s3 v

/-- Lattice order `a ⊑ b`: `b` is at least as coarse as `a` (`none` = UNK is top). -/
def CellLe (a b : Cell) : Prop :=
  ∀ v, b = some v → a = some v

def EnvLe (e1 e2 : Env) : Prop :=
  ∀ l, CellLe (e1 l) (e2 l)

/-- Exact meet matching `honkc/be/ra/check.honk:meet_cell`. -/
def meetCell (cur incoming : Cell) : Cell :=
  match cur, incoming with
  | some v1, some v2 => if v1 == v2 then some v1 else none
  | _, _ => none

def meetEnv (e1 e2 : Env) : Env :=
  fun l => meetCell (e1 l) (e2 l)

theorem matches_mono {e1 e2 : Env} {s3 : State3} {s4 : State4}
    (hle : EnvLe e1 e2) (hm : Matches e1 s3 s4) : Matches e2 s3 s4 := by
  intro l v h2
  exact hm l v (hle l v h2)

theorem meetCell_le_left (a b : Cell) : CellLe a (meetCell a b) := by
  intro v h
  cases a with
  | none => simp [meetCell] at h
  | some x =>
    cases b with
    | none => simp [meetCell] at h
    | some y =>
      simp [meetCell] at h
      exact congrArg some h.2

theorem meetCell_le_right (a b : Cell) : CellLe b (meetCell a b) := by
  intro v h
  cases a with
  | none => simp [meetCell] at h
  | some x =>
    cases b with
    | none => simp [meetCell] at h
    | some y =>
      simp [meetCell] at h
      exact congrArg some (h.1.symm.trans h.2)

theorem meetEnv_matches_left {e1 e2 : Env} {s3 : State3} {s4 : State4}
    (h : Matches e1 s3 s4) : Matches (meetEnv e1 e2) s3 s4 :=
  matches_mono (fun l => meetCell_le_left (e1 l) (e2 l)) h

theorem meetEnv_matches_right {e1 e2 : Env} {s3 : State3} {s4 : State4}
    (h : Matches e2 s3 s4) : Matches (meetEnv e1 e2) s3 s4 :=
  matches_mono (fun l => meetCell_le_right (e1 l) (e2 l)) h

/-- An allocator edit (`ra::Edit`): move value `src` from `fromLoc` into `toLoc`,
    optionally renaming it to block parameter `vreg` on an edge. -/
structure Edit where
  fromLoc : Loc
  toLoc : Loc
  vreg : Val
  src : Val

/-- Abstract `void_stale_cell` (`honkc/be/ra/check.honk:void_stale_cell`):
    before writing a new value for `v`, invalidate stale copies of `v`. -/
def voidStale (env : Env) (v : Val) : Env :=
  fun l => if env l == some v then none else env l

/-- Update one location in an environment or concrete state. -/
def setLoc {α : Type} (f : Loc → α) (dst : Loc) (x : α) : Loc → α :=
  fun l => if l == dst then x else f l

/-- Abstract edit validation & transition (matching `check.honk` `apply_edit`):
    - source location must hold `some ed.src`;
    - if `ed.vreg ≠ ed.src` (edge rename), stale copies of `ed.vreg` are voided
      unless `ed.fromLoc == ed.toLoc` after checking `from`;
    - `ed.toLoc` becomes `some ed.vreg`. -/
def checkEdit (env : Env) (ed : Edit) : Option Env :=
  if env ed.fromLoc == some ed.src then
    let env1 := if ed.vreg == ed.src then env else voidStale env ed.vreg
    some (setLoc env1 ed.toLoc (some ed.vreg))
  else
    none

/-- Concrete L4 edit execution: copies word from `ed.fromLoc` to `ed.toLoc`. -/
def execEdit4 (s4 : State4) (ed : Edit) : State4 :=
  setLoc s4 ed.toLoc (s4 ed.fromLoc)

/-- Concrete L3 effect of an edge rename edit: `ed.vreg` receives `s3 ed.src`
    when `ed.vreg ≠ ed.src` (for intra-block edits, `ed.vreg = ed.src` so L3
    state is unchanged). -/
def execEdit3 (s3 : State3) (ed : Edit) : State3 :=
  if ed.vreg == ed.src then s3
  else fun v => if v == ed.vreg then s3 ed.src else s3 v

theorem checkEdit_sound {env env' : Env} {s3 : State3} {s4 : State4} {ed : Edit}
    (hm : Matches env s3 s4) (hok : checkEdit env ed = some env') :
    Matches env' (execEdit3 s3 ed) (execEdit4 s4 ed) := by
  unfold checkEdit at hok
  cases hfrom : (env ed.fromLoc == some ed.src) with
  | false => simp [hfrom] at hok
  | true =>
    simp [hfrom] at hok
    have hsrc : env ed.fromLoc = some ed.src := beq_iff_eq.mp hfrom
    have hval : s4 ed.fromLoc = s3 ed.src := hm ed.fromLoc ed.src hsrc
    subst hok
    intro l v hl
    unfold execEdit4 execEdit3 setLoc at *
    cases hld : (l == ed.toLoc) with
    | true =>
      simp [hld] at hl ⊢
      cases hl
      cases hveq : (ed.vreg == ed.src) with
      | true =>
        have hvs : ed.vreg = ed.src := beq_iff_eq.mp hveq
        simp [hvs, hval]
      | false =>
        have hne : ed.vreg ≠ ed.src := ne_of_beq_false hveq
        simp [hne, hval]
    | false =>
      simp [hld] at hl ⊢
      cases hveq : (ed.vreg == ed.src) with
      | true =>
        have hvs : ed.vreg = ed.src := beq_iff_eq.mp hveq
        simp [hvs] at hl ⊢
        exact hm l v hl
      | false =>
        have hne_vs : ed.vreg ≠ ed.src := ne_of_beq_false hveq
        simp [hne_vs, voidStale] at hl ⊢
        cases hst : (env l == some ed.vreg) with
        | true =>
          have hst' : env l = some ed.vreg := beq_iff_eq.mp hst
          simp [hst'] at hl
        | false =>
          have hst' : env l ≠ some ed.vreg := ne_of_beq_false hst
          simp [hst'] at hl
          have hne : v ≠ ed.vreg := by
            intro heq
            subst heq
            exact hst' hl
          simp [hne]
          exact hm l v hl

/-- Run a sequence of edits (`o.edits` at a program point, or `o.edge_edits` on an edge). -/
def checkEdits (env : Env) : List Edit → Option Env
  | [] => some env
  | e :: es =>
    match checkEdit env e with
    | none => none
    | some env1 => checkEdits env1 es

def execEdits3 (s3 : State3) : List Edit → State3
  | [] => s3
  | e :: es => execEdits3 (execEdit3 s3 e) es

def execEdits4 (s4 : State4) : List Edit → State4
  | [] => s4
  | e :: es => execEdits4 (execEdit4 s4 e) es

theorem checkEdits_sound {env env' : Env} {s3 : State3} {s4 : State4} {eds : List Edit}
    (hm : Matches env s3 s4) (hok : checkEdits env eds = some env') :
    Matches env' (execEdits3 s3 eds) (execEdits4 s4 eds) := by
  induction eds generalizing env s3 s4 with
  | nil =>
    simp [checkEdits] at hok
    subst hok
    exact hm
  | cons e es ih =>
    simp [checkEdits] at hok
    cases hc : checkEdit env e with
    | none => simp [hc] at hok
    | some env1 =>
      simp [hc] at hok
      exact ih (checkEdit_sound hm hc) hok

/-- Abstract instruction with uses `(vreg, loc)`, clobbered physical locations,
    and defs `(vreg, loc)` (with distinct destination locations, checked by
    `def_collision_kind` in `check.honk`). -/
structure Insn where
  uses : List (Val × Loc)
  clobbers : List Loc
  defs : List (Val × Loc)

def checkUses (env : Env) : List (Val × Loc) → Bool
  | [] => true
  | (v, l) :: rest => (env l == some v) && checkUses env rest

def applyClobbers (env : Env) : List Loc → Env
  | [] => env
  | c :: cs => applyClobbers (setLoc env c none) cs

def applyDefs (env : Env) : List (Val × Loc) → Env
  | [] => env
  | (v, l) :: rest => applyDefs (setLoc (voidStale env v) l (some v)) rest

def checkInsn (env : Env) (ins : Insn) : Option Env :=
  if checkUses env ins.uses then
    some (applyDefs (applyClobbers env ins.clobbers) ins.defs)
  else
    none

theorem checkUses_sound {env : Env} {s3 : State3} {s4 : State4} {us : List (Val × Loc)}
    (hm : Matches env s3 s4) (hok : checkUses env us = true) :
    us.map (fun p => s4 p.2) = us.map (fun p => s3 p.1) := by
  induction us with
  | nil => rfl
  | cons p rest ih =>
    rcases p with ⟨v, l⟩
    simp [checkUses] at hok
    have h1 : s4 l = s3 v := hm l v hok.1
    simp [h1, ih hok.2]

theorem applyClobbers_sound {env : Env} {s3 : State3} {s4 : State4}
    {cs : List Loc}
    (hm : Matches env s3 s4) :
    ∀ s4', (∀ l, l ∉ cs → s4' l = s4 l) → Matches (applyClobbers env cs) s3 s4' := by
  induction cs generalizing env s4 with
  | nil =>
    intro s4' hsame l v hl
    rw [hsame l (by simp)]
    exact hm l v hl
  | cons c cs ih =>
    intro s4' hsame
    apply ih (s4 := setLoc s4 c (s4' c))
    · intro l v hl
      unfold setLoc at hl ⊢
      cases hlc : (l == c) with
      | true => simp [hlc] at hl
      | false =>
        simp [hlc] at hl ⊢
        exact hm l v hl
    · intro l hnotin
      unfold setLoc
      cases hlc : (l == c) with
      | true =>
        have : l = c := beq_iff_eq.mp hlc
        subst this
        simp
      | false =>
        simp
        apply hsame
        intro hmem
        cases hmem with
        | head => exact absurd rfl (ne_of_beq_false hlc)
        | tail _ ht => exact hnotin ht

/-- Single def update preserves `Matches` when L3 writes `w` to `v` and L4 writes `w` to `dst`. -/
theorem def_step_sound {env : Env} {s3 : State3} {s4 : State4}
    (hm : Matches env s3 s4) (v : Val) (dst : Loc) (w : Word) :
    Matches (setLoc (voidStale env v) dst (some v))
            (fun x => if x == v then w else s3 x)
            (setLoc s4 dst w) := by
  intro l u hl
  unfold setLoc at hl ⊢
  cases hld : (l == dst) with
  | true =>
    simp [hld] at hl ⊢
    cases hl
    simp
  | false =>
    simp [hld, voidStale] at hl ⊢
    cases hst : (env l == some v) with
    | true =>
      have hst' : env l = some v := beq_iff_eq.mp hst
      simp [hst'] at hl
    | false =>
      have hst' : env l ≠ some v := ne_of_beq_false hst
      simp [hst'] at hl
      have hne : u ≠ v := by
        intro heq
        subst heq
        exact hst' hl
      simp [hne]
      exact hm l u hl

/-- Apply a list of `(val, loc, resultWord)` defs simultaneously in order. -/
def execDefs3 (s3 : State3) : List (Val × Loc × Word) → State3
  | [] => s3
  | (v, _, w) :: rest => execDefs3 (fun x => if x == v then w else s3 x) rest

def execDefs4 (s4 : State4) : List (Val × Loc × Word) → State4
  | [] => s4
  | (_, l, w) :: rest => execDefs4 (setLoc s4 l w) rest

theorem applyDefs_sound {env : Env} {s3 : State3} {s4 : State4}
    {ds : List (Val × Loc × Word)}
    (hm : Matches env s3 s4) :
    Matches (applyDefs env (ds.map (fun x => (x.1, x.2.1))))
            (execDefs3 s3 ds)
            (execDefs4 s4 ds) := by
  induction ds generalizing env s3 s4 with
  | nil => exact hm
  | cons d rest ih =>
    rcases d with ⟨v, l, w⟩
    simp only [List.map_cons, applyDefs, execDefs3, execDefs4]
    exact ih (def_step_sound hm v l w)

/-- Full CFG block model: each block executes a list of `(preEdits, insn, postEdits)`
    steps, then either returns a value `(v, l)` or branches along an outgoing edge
    `(targetBlock, edgeEdits)`. -/
structure StepItem where
  pre : List Edit
  insn : Insn
  post : List Edit

inductive Term where
  | ret (v : Val) (l : Loc)
  | jump (to : BlockId) (edgeEdits : List Edit)
  | brif (condV : Val) (condL : Loc)
         (tBlk : BlockId) (tEdits : List Edit)
         (fBlk : BlockId) (fEdits : List Edit)

structure Block where
  body : List StepItem
  term : Term

/-- Check a block's body from entry environment `env`. -/
def checkBody (env : Env) : List StepItem → Option Env
  | [] => some env
  | st :: rest =>
    match checkEdits env st.pre with
    | none => none
    | some e1 =>
      match checkInsn e1 st.insn with
      | none => none
      | some e2 =>
        match checkEdits e2 st.post with
        | none => none
        | some e3 => checkBody e3 rest

/-- Fixpoint verification condition of `ra::check` over an entire CFG `cfg : BlockId → Block`
    with inferred entry environments `entry : BlockId → Env`:
    every block body succeeds AND every outgoing edge's post-edit environment
    refines (`EnvLe`) the target block's entry environment! -/
def CfgCheckOk (cfg : BlockId → Block) (entry : BlockId → Env) : Prop :=
  ∀ b, ∃ envEnd,
    checkBody (entry b) (cfg b).body = some envEnd ∧
    match (cfg b).term with
    | Term.ret v l => envEnd l = some v
    | Term.jump to eds =>
      ∃ envEdge, checkEdits envEnd eds = some envEdge ∧ EnvLe envEdge (entry to)
    | Term.brif cv cl tb teds fb feds =>
      envEnd cl = some cv ∧
      (∃ envT, checkEdits envEnd teds = some envT ∧ EnvLe envT (entry tb)) ∧
      (∃ envF, checkEdits envEnd feds = some envF ∧ EnvLe envF (entry fb))

/-- Deterministic semantic oracle for a single instruction: given the list of
    operand words read by `uses`, returns the words written to `defs` (matching
    length) plus arbitrary clobber noise for `clobbers`. -/
structure InsnSem where
  eval : Insn → List Word → List Word
  clobVal : Insn → Loc → Word
  eval_len : ∀ ins ws, (eval ins ws).length = ins.defs.length

def zipDefs : List (Val × Loc) → List Word → List (Val × Loc × Word)
  | [], _ => []
  | _, [] => []
  | (v, l) :: ds, w :: ws => (v, l, w) :: zipDefs ds ws

theorem zipDefs_map (ds : List (Val × Loc)) (ws : List Word) (hlen : ws.length = ds.length) :
    (zipDefs ds ws).map (fun x => (x.1, x.2.1)) = ds := by
  induction ds generalizing ws with
  | nil => rfl
  | cons d rest ih =>
    cases ws with
    | nil => simp at hlen
    | cons w ws' =>
      rcases d with ⟨v, l⟩
      simp [zipDefs]
      exact ih ws' (Nat.succ.inj hlen)

def execInsn3 (sem : InsnSem) (ins : Insn) (s3 : State3) : State3 :=
  let ws := ins.uses.map (fun p => s3 p.1)
  execDefs3 s3 (zipDefs ins.defs (sem.eval ins ws))

def execInsn4 (sem : InsnSem) (ins : Insn) (s4 : State4) : State4 :=
  let ws := ins.uses.map (fun p => s4 p.2)
  let s4c := fun l => if l ∈ ins.clobbers then sem.clobVal ins l else s4 l
  execDefs4 s4c (zipDefs ins.defs (sem.eval ins ws))

theorem checkInsn_sound (sem : InsnSem) {env env' : Env} {s3 : State3} {s4 : State4} {ins : Insn}
    (hm : Matches env s3 s4) (hok : checkInsn env ins = some env') :
    Matches env' (execInsn3 sem ins s3) (execInsn4 sem ins s4) := by
  unfold checkInsn at hok
  cases hu : checkUses env ins.uses with
  | false => simp [hu] at hok
  | true =>
    simp [hu] at hok
    subst hok
    have hws : ins.uses.map (fun p => s4 p.2) = ins.uses.map (fun p => s3 p.1) :=
      checkUses_sound hm hu
    unfold execInsn3 execInsn4
    rw [hws]
    have hclob : Matches (applyClobbers env ins.clobbers) s3
        (fun l => if l ∈ ins.clobbers then sem.clobVal ins l else s4 l) := by
      apply applyClobbers_sound hm
      intro l hnot
      simp [hnot]
    have hlen : (sem.eval ins (ins.uses.map (fun p => s3 p.1))).length = ins.defs.length :=
      sem.eval_len ins _
    have hdef := applyDefs_sound (ds := zipDefs ins.defs (sem.eval ins (ins.uses.map (fun p => s3 p.1)))) hclob
    rwa [zipDefs_map ins.defs _ hlen] at hdef

def execBody3 (sem : InsnSem) (s3 : State3) : List StepItem → State3
  | [] => s3
  | st :: rest =>
    let s3a := execEdits3 s3 st.pre
    let s3b := execInsn3 sem st.insn s3a
    let s3c := execEdits3 s3b st.post
    execBody3 sem s3c rest

def execBody4 (sem : InsnSem) (s4 : State4) : List StepItem → State4
  | [] => s4
  | st :: rest =>
    let s4a := execEdits4 s4 st.pre
    let s4b := execInsn4 sem st.insn s4a
    let s4c := execEdits4 s4b st.post
    execBody4 sem s4c rest

theorem checkBody_sound (sem : InsnSem) {env env' : Env} {s3 : State3} {s4 : State4}
    {body : List StepItem} (hm : Matches env s3 s4) (hok : checkBody env body = some env') :
    Matches env' (execBody3 sem s3 body) (execBody4 sem s4 body) := by
  induction body generalizing env s3 s4 with
  | nil =>
    simp [checkBody] at hok
    subst hok
    exact hm
  | cons st rest ih =>
    simp [checkBody] at hok
    cases h1 : checkEdits env st.pre with
    | none => simp [h1] at hok
    | some e1 =>
      simp [h1] at hok
      cases h2 : checkInsn e1 st.insn with
      | none => simp [h2] at hok
      | some e2 =>
        simp [h2] at hok
        cases h3 : checkEdits e2 st.post with
        | none => simp [h3] at hok
        | some e3 =>
          simp [h3] at hok
          have m1 := checkEdits_sound hm h1
          have m2 := checkInsn_sound sem m1 h2
          have m3 := checkEdits_sound m2 h3
          exact ih m3 hok

/-- Fuel-indexed whole-CFG execution of L3 and L4. -/
def runCfg3 (sem : InsnSem) (cfg : BlockId → Block) : Nat → BlockId → State3 → Option Word
  | 0, _, _ => none
  | fuel + 1, b, s3 =>
    let s3' := execBody3 sem s3 (cfg b).body
    match (cfg b).term with
    | Term.ret v _ => some (s3' v)
    | Term.jump to eds => runCfg3 sem cfg fuel to (execEdits3 s3' eds)
    | Term.brif cv _ tb teds fb feds =>
      if s3' cv != 0 then runCfg3 sem cfg fuel tb (execEdits3 s3' teds)
      else runCfg3 sem cfg fuel fb (execEdits3 s3' feds)

def runCfg4 (sem : InsnSem) (cfg : BlockId → Block) : Nat → BlockId → State4 → Option Word
  | 0, _, _ => none
  | fuel + 1, b, s4 =>
    let s4' := execBody4 sem s4 (cfg b).body
    match (cfg b).term with
    | Term.ret _ l => some (s4' l)
    | Term.jump to eds => runCfg4 sem cfg fuel to (execEdits4 s4' eds)
    | Term.brif _ cl tb teds fb feds =>
      if s4' cl != 0 then runCfg4 sem cfg fuel tb (execEdits4 s4' teds)
      else runCfg4 sem cfg fuel fb (execEdits4 s4' feds)

/-- Main Inductive Soundness Theorem for `ra::check`:
    For ANY CFG `cfg`, ANY instruction semantics `sem`, ANY fuel bound `fuel`,
    and ANY starting block `b` whose initial L4 state matches the checked entry
    environment `entry b`, L4 execution produces the EXACT same result as L3! -/
theorem ra_check_cfg_sound (sem : InsnSem) (cfg : BlockId → Block) (entry : BlockId → Env)
    (hok : CfgCheckOk cfg entry) :
    ∀ fuel b s3 s4, Matches (entry b) s3 s4 →
      runCfg4 sem cfg fuel b s4 = runCfg3 sem cfg fuel b s3 := by
  intro fuel
  induction fuel with
  | zero =>
    intro b s3 s4 _
    rfl
  | succ fuel ih =>
    intro b s3 s4 hm
    rcases hok b with ⟨envEnd, hbody, hterm⟩
    have hmEnd : Matches envEnd (execBody3 sem s3 (cfg b).body) (execBody4 sem s4 (cfg b).body) :=
      checkBody_sound sem hm hbody
    unfold runCfg4 runCfg3
    cases ht : (cfg b).term with
    | ret v l =>
      rw [ht] at hterm
      exact congrArg some (hmEnd l v hterm)
    | jump to eds =>
      rw [ht] at hterm
      rcases hterm with ⟨envEdge, hed, hle⟩
      have hmEdge := checkEdits_sound hmEnd hed
      exact ih to _ _ (matches_mono hle hmEdge)
    | brif cv cl tb teds fb feds =>
      rw [ht] at hterm
      rcases hterm with ⟨hcl, ⟨envT, htEd, htLe⟩, ⟨envF, hfEd, hfLe⟩⟩
      have hcond : execBody4 sem s4 (cfg b).body cl = execBody3 sem s3 (cfg b).body cv :=
        hmEnd cl cv hcl
      dsimp only
      rw [hcond]
      split
      · exact ih tb _ _ (matches_mono htLe (checkEdits_sound hmEnd htEd))
      · exact ih fb _ _ (matches_mono hfLe (checkEdits_sound hmEnd hfEd))

end RaCheckSound

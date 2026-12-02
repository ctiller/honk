-- HonkRup: a Lean 4 core-only (zero-import) RUP UNSAT certificate checker
-- matching `honkc/proof/proof_rup_check.honk`'s exact literal encoding
-- (`var = l / 2`, `neg = l % 2 == 1`), proved sound once.
-- Any RUP UNSAT proof emitted by `honkc`'s `bv_decide` can be checked directly
-- by Lean's kernel via `HonkRup.rupCheck_sound cnf proof (by decide +kernel)`.
namespace HonkRup

/-- Literal encoding matching `honkc/proof/proof_rup_check.honk`:
    variable `v` positive is `2*v`, negative is `2*v + 1`. -/
abbrev Lit := Nat
abbrev Clause := List Lit
abbrev Cnf := List Clause
abbrev RupProof := List Clause

def negLit (l : Lit) : Lit :=
  if l % 2 == 0 then l + 1 else l - 1

def litEval (σ : Nat → Bool) (l : Lit) : Bool :=
  if l % 2 == 0 then σ (l / 2) else !(σ (l / 2))

def clauseEval (σ : Nat → Bool) : Clause → Bool
  | [] => false
  | l :: ls => litEval σ l || clauseEval σ ls

def cnfEval (σ : Nat → Bool) : Cnf → Bool
  | [] => true
  | c :: cs => clauseEval σ c && cnfEval σ cs

-- Partial assignment represented as a list of literals asserted true.
def litIn (l : Lit) : List Lit → Bool
  | [] => false
  | x :: xs => (x == l) || litIn l xs

def trailHolds (σ : Nat → Bool) : List Lit → Prop
  | [] => True
  | l :: ls => litEval σ l = true ∧ trailHolds σ ls

theorem litEval_negLit (σ : Nat → Bool) (l : Lit) :
    litEval σ (negLit l) = !(litEval σ l) := by
  unfold negLit litEval Lit at *
  change (if (if l % 2 == 0 then l + 1 else l - 1) % 2 == 0
          then σ ((if l % 2 == 0 then l + 1 else l - 1) / 2)
          else !(σ ((if l % 2 == 0 then l + 1 else l - 1) / 2)))
       = !(if l % 2 == 0 then σ (l / 2) else !(σ (l / 2)))
  have hmod : l % 2 = 0 ∨ l % 2 = 1 := Nat.mod_two_eq_zero_or_one l
  cases hmod with
  | inl h0 =>
    have h1 : (l + 1) % 2 = 1 := by omega
    have h2 : (l + 1) / 2 = l / 2 := by omega
    simp [h0, h1, h2]
  | inr h1 =>
    have h0 : (l - 1) % 2 = 0 := by omega
    have h2 : (l - 1) / 2 = l / 2 := by omega
    simp [h1, h0, h2]

theorem litIn_sound {σ : Nat → Bool} {l : Lit} {tr : List Lit}
    (ht : trailHolds σ tr) (hin : litIn l tr = true) : litEval σ l = true := by
  induction tr with
  | nil => cases hin
  | cons x xs ih =>
    unfold litIn at hin
    cases h : (x == l) with
    | true =>
      have heq : x = l := beq_iff_eq.mp h
      subst heq
      exact ht.1
    | false =>
      simp [h] at hin
      exact ih ht.2 hin

/-- Status of a clause under a trail:
    `0` = satisfied or >= 2 unassigned, `1` = conflict (all false),
    `2` = unit (exact single unassigned literal returned). -/
def scanClause (tr : List Lit) : Clause → Option (Option Lit)
  | [] => some none -- all literals falsified -> conflict
  | l :: ls =>
    if litIn l tr then none -- already satisfied
    else if litIn (negLit l) tr then scanClause tr ls
    else
      -- `l` is unassigned; check that all remaining literals are falsified
      match scanClause tr ls with
      | some none => some (some l) -- unit on `l`
      | _ => none

theorem scanClause_conflict_sound {σ : Nat → Bool} {tr : List Lit} {c : Clause}
    (ht : trailHolds σ tr) (hscan : scanClause tr c = some none) :
    clauseEval σ c = false := by
  induction c with
  | nil => rfl
  | cons l ls ih =>
    unfold scanClause at hscan
    split at hscan
    · cases hscan
    · split at hscan
      · rename_i hneg
        have h1 : litEval σ (negLit l) = true := litIn_sound ht hneg
        rw [litEval_negLit] at h1
        have hl : litEval σ l = false := by cases hlv : litEval σ l <;> simp [hlv] at h1 <;> rfl
        have hls : clauseEval σ ls = false := ih hscan
        simp [clauseEval, hl, hls]
      · split at hscan <;> cases hscan

theorem scanClause_unit_sound {σ : Nat → Bool} {tr : List Lit} {c : Clause} {u : Lit}
    (ht : trailHolds σ tr) (hc : clauseEval σ c = true) (hscan : scanClause tr c = some (some u)) :
    litEval σ u = true := by
  induction c with
  | nil => cases hscan
  | cons l ls ih =>
    unfold scanClause at hscan
    split at hscan
    · cases hscan
    · split at hscan
      · rename_i hneg
        have h1 : litEval σ (negLit l) = true := litIn_sound ht hneg
        rw [litEval_negLit] at h1
        have hl : litEval σ l = false := by cases hlv : litEval σ l <;> simp [hlv] at h1 <;> rfl
        simp [clauseEval, hl] at hc
        exact ih hc hscan
      · cases hs : scanClause tr ls with
        | none => simp [hs] at hscan
        | some o =>
          cases o with
          | none =>
            simp [hs] at hscan
            subst hscan
            have hls : clauseEval σ ls = false := scanClause_conflict_sound ht hs
            simp [clauseEval, hls] at hc
            exact hc
          | some _ => simp [hs] at hscan

/-- One pass of unit propagation over `db`; returns `none` on conflict,
    otherwise `some (newTrail, changed)`. -/
def upPass (db : Cnf) (tr : List Lit) : Option (List Lit × Bool) :=
  match db with
  | [] => some (tr, false)
  | c :: cs =>
    match scanClause tr c with
    | some none => none -- conflict!
    | some (some u) =>
      match upPass cs (u :: tr) with
      | none => none
      | some (tr', _) => some (tr', true)
    | none => upPass cs tr

theorem upPass_sound {σ : Nat → Bool} {db : Cnf} {tr : List Lit}
    (hdb : cnfEval σ db = true) (ht : trailHolds σ tr) :
    match upPass db tr with
    | none => False
    | some (tr', _) => trailHolds σ tr' := by
  induction db generalizing tr with
  | nil => exact ht
  | cons c cs ih =>
    simp [cnfEval] at hdb
    obtain ⟨hc, hcs⟩ := hdb
    unfold upPass
    cases hs : scanClause tr c with
    | none => exact ih hcs ht
    | some o =>
      cases o with
      | none =>
        have hcf := scanClause_conflict_sound ht hs
        rw [hcf] at hc
        cases hc
      | some u =>
        have hu : litEval σ u = true := scanClause_unit_sound ht hc hs
        have ht' : trailHolds σ (u :: tr) := ⟨hu, ht⟩
        have hrec := ih hcs ht'
        cases hp : upPass cs (u :: tr) with
        | none => rw [hp] at hrec; simp [hp]; exact hrec
        | some p => rw [hp] at hrec; simp [hp]; exact hrec

def upLoop : Nat → Cnf → List Lit → Bool
  | 0, _, _ => false
  | n + 1, db, tr =>
    match upPass db tr with
    | none => true -- conflict derived!
    | some (tr', changed) => if changed then upLoop n db tr' else false

theorem upLoop_sound {σ : Nat → Bool} {fuel : Nat} {db : Cnf} {tr : List Lit}
    (hdb : cnfEval σ db = true) (ht : trailHolds σ tr) (h : upLoop fuel db tr = true) :
    False := by
  induction fuel generalizing tr with
  | zero => cases h
  | succ n ih =>
    unfold upLoop at h
    have hp := upPass_sound hdb ht
    cases hpass : upPass db tr with
    | none => rw [hpass] at hp; exact hp
    | some p =>
      rw [hpass] at hp h
      cases p with
      | mk tr' ch =>
        cases ch with
        | false => cases h
        | true => exact ih hp h

/-- Assumes negations of all literals in `c`, checking for immediate contradiction
    (tautology) or deriving conflict via unit propagation. -/
def assumeNeg (c : Clause) : Option (List Lit) :=
  match c with
  | [] => some []
  | l :: ls =>
    match assumeNeg ls with
    | none => none
    | some tr =>
      if litIn l tr then none -- `l` and `negLit l` both present -> tautology
      else some (negLit l :: tr)

theorem assumeNeg_sound {σ : Nat → Bool} {c : Clause} (hc : clauseEval σ c = false) :
    match assumeNeg c with
    | none => False
    | some tr => trailHolds σ tr := by
  induction c with
  | nil => trivial
  | cons l ls ih =>
    simp [clauseEval] at hc
    obtain ⟨hl, hls⟩ := hc
    have hrec := ih hls
    unfold assumeNeg
    cases ha : assumeNeg ls with
    | none => rw [ha] at hrec; exact hrec
    | some tr =>
      rw [ha] at hrec
      cases hin : litIn l tr with
      | true =>
        have hlt := litIn_sound hrec hin
        rw [hl] at hlt
        cases hlt
      | false =>
        simp [hin]
        have hnl : litEval σ (negLit l) = true := by rw [litEval_negLit, hl]; rfl
        exact ⟨hnl, hrec⟩

def rupStepValid (db : Cnf) (c : Clause) : Bool :=
  match assumeNeg c with
  | none => true -- tautological clause
  | some tr => upLoop (db.length + c.length + 1) db tr

theorem rupStepValid_sound {σ : Nat → Bool} {db : Cnf} {c : Clause}
    (hdb : cnfEval σ db = true) (hvalid : rupStepValid db c = true) :
    clauseEval σ c = true := by
  cases hc : clauseEval σ c with
  | true => rfl
  | false =>
    exfalso
    have ha := assumeNeg_sound hc
    unfold rupStepValid at hvalid
    cases han : assumeNeg c with
    | none => rw [han] at ha; exact ha
    | some tr =>
      rw [han] at ha hvalid
      exact upLoop_sound hdb ha hvalid

def rupCheckAux (db : Cnf) : RupProof → Bool
  | [] => false
  | c :: rest =>
    if rupStepValid db c then
      match c with
      | [] => true
      | _ => rupCheckAux (c :: db) rest
    else false

theorem rupCheckAux_sound {σ : Nat → Bool} {db : Cnf} {proof : RupProof}
    (hdb : cnfEval σ db = true) (hchk : rupCheckAux db proof = true) : False := by
  induction proof generalizing db with
  | nil => cases hchk
  | cons c rest ih =>
    unfold rupCheckAux at hchk
    cases hv : rupStepValid db c with
    | false => simp [hv] at hchk
    | true =>
      simp [hv] at hchk
      have hc : clauseEval σ c = true := rupStepValid_sound hdb hv
      cases c with
      | nil => cases hc
      | cons l ls =>
        have hdb' : cnfEval σ ((l :: ls) :: db) = true := by simp [cnfEval, hc, hdb]
        exact ih hdb' hchk

/-- Top-level independent RUP UNSAT checker. -/
def rupCheck (cnf : Cnf) (proof : RupProof) : Bool :=
  rupCheckAux cnf proof

/-- Soundness theorem proved once in Lean 4 core (zero axioms, zero imports):
    if `rupCheck cnf proof = true`, then `cnf` is unsatisfiable under EVERY assignment `σ`. -/
theorem rupCheck_sound (cnf : Cnf) (proof : RupProof)
    (h : rupCheck cnf proof = true) :
    ∀ σ : Nat → Bool, cnfEval σ cnf = false := by
  intro σ
  cases he : cnfEval σ cnf with
  | false => rfl
  | true => exact False.elim (rupCheckAux_sound he h)

-- Concrete kernel-checked example: PHP(3, 2) UNSAT via RUP certificate.
-- Variables: p(i, j) = i * 2 + j for pigeon i in {0,1,2}, hole j in {0,1}.
-- Positive lit = 2*v, negative lit = 2*v + 1.
def php32Cnf : Cnf :=
  [ [0, 2], [4, 6], [8, 10],         -- each pigeon in a hole
    [1, 5], [1, 9], [5, 9],          -- hole 0 at most one pigeon
    [3, 7], [3, 11], [7, 11] ]       -- hole 1 at most one pigeon

def php32Proof : RupProof :=
  [ [5, 11], [1], [] ]

theorem php32_unsat : ∀ σ : Nat → Bool, cnfEval σ php32Cnf = false :=
  rupCheck_sound php32Cnf php32Proof (by decide)

-- Negative kernel check: forged empty-clause proof on PHP(3, 2) MUST be rejected.
theorem php32_forged_rejected : rupCheck php32Cnf [[]] = false := by decide

end HonkRup

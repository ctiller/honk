-- HonkCert: a checker for certificates of honkc's `omega` prover
-- (honkc/proof/proof_omega.honk), proved sound once. A per-VC proof is
--   HonkCert.sound env atoms hs facts g cert (by decide +kernel) ⟨…⟩ ⟨…⟩ ⟨…⟩
-- where the kernel evaluates the checker on closed data and the rest is
-- definitional unfolding (honkc/proof/lean/README.md).
-- Lean core only and no `import`: honkc pastes this text into the header of
-- each exported file, so the proofs below are kept cheap to elaborate.
namespace HonkCert

/-! ### The statement language -/

/-- The n-th element, or `d` past the end. -/
noncomputable def nthD {α : Type} : List α → Nat → α → α
  | [], _, d => d
  | x :: _, 0, _ => x
  | _ :: xs, n + 1, d => nthD xs n d

/-- `c0 + Σ k * env[a]`, folded left to right as honkc writes a term:
`((c0 : Int) + (k1 : Int) * x1 + (k2 : Int) * x2)`. -/
structure Lin where
  c0 : Int
  ts : List (Int × Nat)

noncomputable def Lin.eval (env : List Int) (l : Lin) : Int :=
  l.ts.foldl (fun acc t => acc + t.1 * nthD env t.2 0) l.c0

inductive Op | eq | ne | lt | le | gt | ge

inductive F
  | tt | ff
  | rel (op : Op) (a b : Lin)
  | and (p q : F) | or (p q : F) | not (p : F)

noncomputable def F.eval (env : List Int) : F → Prop
  | .tt => True
  | .ff => False
  | .rel .eq a b => a.eval env = b.eval env
  | .rel .ne a b => a.eval env ≠ b.eval env
  | .rel .lt a b => a.eval env < b.eval env
  | .rel .le a b => a.eval env ≤ b.eval env
  | .rel .gt a b => a.eval env > b.eval env
  | .rel .ge a b => a.eval env ≥ b.eval env
  | .and p q => p.eval env ∧ q.eval env
  | .or p q => p.eval env ∨ q.eval env
  | .not p => ¬ p.eval env

inductive Atom
  | var
  | tdiv (b : Lin) (d : Int)
  | tmod (b : Lin) (d : Int)

inductive Fact | len (i : Nat) | div (q r : Nat)

inductive Cert
  | triv
  | vac (i : Nat)
  | hAnd (i : Nat) (c : Cert)
  | hNotOr (i : Nat) (c : Cert)
  | hOr (i : Nat) (c1 c2 : Cert)
  | hNe (i : Nat) (c1 c2 : Cert)
  | gAnd (c1 c2 : Cert)
  | gOrL (c : Cert) | gOrR (c : Cert)
  | gEq (c1 c2 : Cert)
  | gNeLt (c : Cert) | gNeGt (c : Cert)
  | gNotNot (c : Cert)
  | gNotAnd (c : Cert)
  | gNotOr (c : Cert)
  | gNotTT (c : Cert)
  | gNotRel (c : Cert)
  | fm (useGoal : Bool) (inputs : List (Nat × Nat)) (steps : List (Nat × Nat × Nat × Nat))

/-! ### Integers the kernel decides by evaluation -/

noncomputable def isZero : Int → Bool
  | .ofNat 0 => true
  | _ => false

noncomputable def isNeg : Int → Bool
  | .negSucc _ => true
  | _ => false

noncomputable def isPos : Int → Bool
  | .ofNat (_ + 1) => true
  | _ => false

noncomputable def intEq (a b : Int) : Bool := isZero (a - b)

noncomputable def linEq : List (Int × Nat) → List (Int × Nat) → Bool
  | [], [] => true
  | (k, a) :: xs, (k', a') :: ys => intEq k k' && Nat.beq a a' && linEq xs ys
  | _, _ => false

/-! ### Rows: `c0 + Σ cs[i] * env[i] ≤ 0`, coefficients dense by atom index -/

abbrev Row := Int × List Int

noncomputable def hd : List Int → Int
  | [] => 0
  | x :: _ => x

noncomputable def tl : List Int → List Int
  | [] => []
  | _ :: xs => xs

noncomputable def evalV : List Int → List Int → Int
  | [], _ => 0
  | k :: ks, e => k * hd e + evalV ks (tl e)

noncomputable def addV : List Int → List Int → List Int
  | [], ys => ys
  | x :: xs, [] => x :: xs
  | x :: xs, y :: ys => (x + y) :: addV xs ys

noncomputable def scaleV (m : Int) : List Int → List Int
  | [] => []
  | k :: ks => m * k :: scaleV m ks

noncomputable def single (k : Int) : Nat → List Int
  | 0 => [k]
  | n + 1 => 0 :: single k n

noncomputable def toV : List (Int × Nat) → List Int
  | [] => []
  | (k, a) :: ts => addV (single k a) (toV ts)

noncomputable def gcdV : List Int → Nat
  | [] => 0
  | k :: ks => Nat.gcd k.natAbs (gcdV ks)

noncomputable def divV (g : Int) : List Int → List Int
  | [] => []
  | k :: ks => k / g :: divV g ks

noncomputable def allZero : List Int → Bool
  | [] => true
  | k :: ks => isZero k && allZero ks

noncomputable def normWith (g : Nat) (r : Row) : Row :=
  bif Nat.blt 1 g then ⟨-((-r.1) / (g : Int)), divV g r.2⟩ else r

/-- Divides by the gcd g of the coefficients and c0 by ceil(c0 / g), when g > 1. -/
noncomputable def norm (r : Row) : Row := normWith (gcdV r.2) r

/-- `a - b + e`, unnormalized. -/
noncomputable def subR (a b : Lin) (e : Int) : Row :=
  ⟨a.c0 - b.c0 + e, addV (toV a.ts) (scaleV (-1) (toV b.ts))⟩

noncomputable def diff (a b : Lin) (e : Int) : Row := norm (subR a b e)

noncomputable def relRows : Op → Lin → Lin → List Row
  | .le, a, b => [diff a b 0]
  | .lt, a, b => [diff a b 1]
  | .ge, a, b => [diff b a 0]
  | .gt, a, b => [diff b a 1]
  | .eq, a, b => [diff a b 0, diff b a 0]
  | .ne, _, _ => []

noncomputable def negOp : Op → Op
  | .eq => .ne | .ne => .eq | .lt => .ge | .ge => .lt | .le => .gt | .gt => .le

noncomputable def rowsOf : F → List Row
  | .and p q => rowsOf p ++ rowsOf q
  | .not (.rel op a b) => relRows (negOp op) a b
  | .rel op a b => relRows op a b
  | _ => []

noncomputable def isTT : F → Bool
  | .tt => true
  | _ => false

noncomputable def isFF : F → Bool
  | .ff => true
  | _ => false

noncomputable def vacuous : F → Bool
  | .ff => true
  | .not p => isTT p
  | .and p q => vacuous p || vacuous q
  | _ => false

noncomputable def mkNot : F → F
  | .not q => q
  | p => .not p

noncomputable def opConst : Op → Int → Bool
  | .eq, c => isZero c
  | .ne, c => isPos c || isNeg c
  | .lt, c => isNeg c
  | .le, c => isNeg c || isZero c
  | .gt, c => isPos c
  | .ge, c => isPos c || isZero c

noncomputable def immTrue : F → Bool
  | .tt => true
  | .not p => isFF p
  | .and p q => immTrue p && immTrue q
  | .or p q => immTrue p || immTrue q
  | .rel op a b => allZero (subR a b 0).2 && opConst op (subR a b 0).1
  | _ => false

/-! ### Fourier-Motzkin: rows by index, a missing one reads as `0 ≤ 0` -/

noncomputable def rowAt (rs : List Row) (k : Nat) : Row := nthD rs k ⟨0, []⟩

noncomputable def inputRows (hs : List F) : List (Nat × Nat) → List Row
  | [] => []
  | (i, k) :: is => rowAt (rowsOf (nthD hs i .tt)) k :: inputRows hs is

noncomputable def comb (ma : Nat) (ra : Row) (mb : Nat) (rb : Row) : Row :=
  norm ⟨(ma : Int) * ra.1 + (mb : Int) * rb.1, addV (scaleV ma ra.2) (scaleV mb rb.2)⟩

noncomputable def runSteps : List Row → List (Nat × Nat × Nat × Nat) → List Row
  | rows, [] => rows
  | rows, (a, b, ma, mb) :: st => runSteps (rows ++ [comb ma (rowAt rows a) mb (rowAt rows b)]) st

noncomputable def badRow (r : Row) : Bool := allZero r.2 && isPos r.1

noncomputable def fmCheck (hs : List F) (inputs : List (Nat × Nat)) (steps : List (Nat × Nat × Nat × Nat)) : Bool :=
  let rows := runSteps (inputRows hs inputs) steps
  badRow (rowAt rows (rows.length - 1))

/-! ### The certificate walk -/

noncomputable def optAll {α : Type} : Option α → (α → Bool) → Bool
  | some a, f => f a
  | none, _ => false

noncomputable def setAt {α : Type} : List α → Nat → α → List α
  | [], _, _ => []
  | _ :: xs, 0, y => y :: xs
  | x :: xs, n + 1, y => x :: setAt xs n y

noncomputable def andParts : F → Option (F × F)
  | .and p q => some (p, q)
  | _ => none

noncomputable def orParts : F → Option (F × F)
  | .or p q => some (p, q)
  | _ => none

-- Each of these matches one constructor level only: nested patterns make
-- the soundness lemmas' case analyses expensive to elaborate.
noncomputable def notOr : F → Option (F × F)
  | .or p q => some (mkNot p, mkNot q)
  | _ => none

noncomputable def notOrParts : F → Option (F × F)
  | .not p => notOr p
  | _ => none

noncomputable def eqOp : Op → Lin → Lin → Option (Lin × Lin)
  | .eq, a, b => some (a, b)
  | _, _, _ => none

noncomputable def neOp : Op → Lin → Lin → Option (Lin × Lin)
  | .ne, a, b => some (a, b)
  | _, _, _ => none

noncomputable def eqParts : F → Option (Lin × Lin)
  | .rel op a b => eqOp op a b
  | _ => none

noncomputable def neRel : F → Option (Lin × Lin)
  | .rel op a b => neOp op a b
  | _ => none

noncomputable def neParts : F → Option (Lin × Lin)
  | .rel op a b => neOp op a b
  | .not p => eqParts p
  | _ => none

noncomputable def pushNot1 : F → Option (Nat × F)
  | .not p => some (0, p)
  | .and p q => some (1, .or (mkNot p) (mkNot q))
  | .or p q => some (2, .and (mkNot p) (mkNot q))
  | .tt => some (3, .ff)
  | .rel op a b => some (4, .rel (negOp op) a b)
  | .ff => none

/-- The goal a negated goal leaves, tagged by its step:
0 gNotNot, 1 gNotAnd, 2 gNotOr, 3 gNotTT, 4 gNotRel. -/
noncomputable def pushNot : F → Option (Nat × F)
  | .not p => pushNot1 p
  | _ => none

noncomputable def check (hs : List F) (g : F) : Cert → Bool
  | .triv => immTrue g
  | .vac i => vacuous (nthD hs i .tt)
  | .hAnd i c => optAll (andParts (nthD hs i .tt)) fun pq => check (setAt hs i pq.1 ++ [pq.2]) g c
  | .hNotOr i c => optAll (notOrParts (nthD hs i .tt)) fun pq => check (setAt hs i pq.1 ++ [pq.2]) g c
  | .hOr i c1 c2 => optAll (orParts (nthD hs i .tt)) fun pq =>
      check (setAt hs i pq.1) g c1 && check (setAt hs i pq.2) g c2
  | .hNe i c1 c2 => optAll (neParts (nthD hs i .tt)) fun ab =>
      check (setAt hs i (.rel .lt ab.1 ab.2)) g c1 && check (setAt hs i (.rel .gt ab.1 ab.2)) g c2
  | .gAnd c1 c2 => optAll (andParts g) fun pq => check hs pq.1 c1 && check hs pq.2 c2
  | .gOrL c => optAll (orParts g) fun pq => check hs pq.1 c
  | .gOrR c => optAll (orParts g) fun pq => check hs pq.2 c
  | .gEq c1 c2 => optAll (eqParts g) fun ab =>
      check hs (.rel .le ab.1 ab.2) c1 && check hs (.rel .ge ab.1 ab.2) c2
  | .gNeLt c => optAll (neRel g) fun ab => check hs (.rel .lt ab.1 ab.2) c
  | .gNeGt c => optAll (neRel g) fun ab => check hs (.rel .gt ab.1 ab.2) c
  | .gNotNot c => optAll (pushNot g) fun kg => Nat.beq kg.1 0 && check hs kg.2 c
  | .gNotAnd c => optAll (pushNot g) fun kg => Nat.beq kg.1 1 && check hs kg.2 c
  | .gNotOr c => optAll (pushNot g) fun kg => Nat.beq kg.1 2 && check hs kg.2 c
  | .gNotTT c => optAll (pushNot g) fun kg => Nat.beq kg.1 3 && check hs kg.2 c
  | .gNotRel c => optAll (pushNot g) fun kg => Nat.beq kg.1 4 && check hs kg.2 c
  | .fm u is st => fmCheck (bif u then hs ++ [.not g] else hs) is st

/-! ### Root: derived facts (proof_omega.honk arithmetic_hyps) -/

noncomputable def divSem (b : Lin) (d : Int) (q r : Nat) : F :=
  .and (.rel .eq b ⟨0, [(d, q), (1, r)]⟩)
    (.or (.and (.rel .ge b ⟨0, []⟩) (.and (.rel .ge ⟨0, [(1, r)]⟩ ⟨0, []⟩) (.rel .lt ⟨0, [(1, r)]⟩ ⟨d, []⟩)))
      (.and (.rel .lt b ⟨0, []⟩) (.and (.rel .gt ⟨0, [(1, r)]⟩ ⟨-d, []⟩) (.rel .le ⟨0, [(1, r)]⟩ ⟨0, []⟩))))

noncomputable def sameDiv (b : Lin) (d : Int) (b' : Lin) (d' : Int) : Bool :=
  intEq b.c0 b'.c0 && linEq b.ts b'.ts && intEq d d' && isPos d

/-- A division fact whose atoms do not match is `True`, which proves nothing. -/
noncomputable def divFact (q r : Nat) : Atom → Atom → F
  | .tdiv b d, .tmod b' d' => bif sameDiv b d b' d' then divSem b d q r else .tt
  | _, _ => .tt

noncomputable def factsF (atoms : List Atom) : List Fact → List F
  | [] => []
  | .len i :: fs => .rel .ge ⟨0, [(1, i)]⟩ ⟨0, []⟩ :: factsF atoms fs
  | .div q r :: fs => divFact q r (nthD atoms q .var) (nthD atoms r .var) :: factsF atoms fs

noncomputable def checkRoot (atoms : List Atom) (hs : List F) (facts : List Fact) (g : F) (c : Cert) : Bool :=
  check (hs ++ factsF atoms facts) g c

/-! ### What the caller supplies -/

noncomputable def AtomOk (env : List Int) (x : Int) : Atom → Prop
  | .var => x = x
  | .tdiv b d => x = Int.tdiv (b.eval env) d
  | .tmod b d => x = Int.tmod (b.eval env) d

/-- One conjunct per env entry, paired with `atoms` in order; the lists must
have the same length. -/
noncomputable def AtomsOkAux (env : List Int) : List Int → List Atom → Prop
  | [], [] => True
  | x :: xs, a :: as => AtomOk env x a ∧ AtomsOkAux env xs as
  | _, _ => False

noncomputable def AtomsOk (env : List Int) (atoms : List Atom) : Prop := AtomsOkAux env env atoms

noncomputable def LensOk (env : List Int) : List Fact → Prop
  | [] => True
  | .len i :: fs => 0 ≤ nthD env i 0 ∧ LensOk env fs
  | .div _ _ :: fs => LensOk env fs

noncomputable def AllEval (env : List Int) : List F → Prop
  | [] => True
  | h :: hs => h.eval env ∧ AllEval env hs

/-! ### Soundness -/

section Sound
variable (env : List Int)

noncomputable def RowOk (r : Row) : Prop := r.1 + evalV r.2 env ≤ 0

noncomputable def RowsOk : List Row → Prop
  | [] => True
  | r :: rs => RowOk env r ∧ RowsOk rs

theorem isZero_iff : ∀ c : Int, isZero c = true ↔ c = 0
  | .ofNat 0 => ⟨fun _ => rfl, fun _ => rfl⟩
  | .ofNat (n + 1) => ⟨fun h => (nomatch h), fun h => by cases h⟩
  | .negSucc n => ⟨fun h => (nomatch h), fun h => (nomatch h)⟩
theorem isNeg_iff : ∀ c : Int, isNeg c = true ↔ c < 0
  | .ofNat n => ⟨fun h => (nomatch h), fun h => absurd h (Int.not_lt.2 (Int.natCast_nonneg n))⟩
  | .negSucc n => ⟨fun _ => Int.negSucc_lt_zero n, fun _ => rfl⟩
theorem isPos_iff : ∀ c : Int, isPos c = true ↔ 0 < c
  | .ofNat 0 => ⟨fun h => (nomatch h), fun h => absurd h (Int.lt_irrefl 0)⟩
  | .ofNat (n + 1) => ⟨fun _ => Int.ofNat_succ_pos n, fun _ => rfl⟩
  | .negSucc n => ⟨fun h => (nomatch h),
      fun h => absurd (Int.lt_trans h (Int.negSucc_lt_zero n)) (Int.lt_irrefl 0)⟩

theorem nthD_eval : ∀ {hs : List F} (i : Nat), AllEval env hs → (nthD hs i .tt).eval env
  | [], _, _ => trivial
  | _ :: _, 0, h => h.1
  | _ :: _, i + 1, h => nthD_eval i h.2

theorem rowAt_ok : ∀ {rs : List Row} (k : Nat), RowsOk env rs → RowOk env (rowAt rs k)
  | [], _, _ => Int.le_refl 0
  | _ :: _, 0, h => h.1
  | _ :: _, k + 1, h => rowAt_ok (rs := _) k h.2

theorem allEval_setAt : ∀ {hs : List F} {i : Nat} {p : F},
    AllEval env hs → p.eval env → AllEval env (setAt hs i p)
  | [], _, _, h, _ => h
  | _ :: _, 0, _, h, hp => ⟨hp, h.2⟩
  | _ :: _, _ + 1, _, h, hp => ⟨h.1, allEval_setAt h.2 hp⟩

theorem allEval_append : ∀ {xs ys : List F}, AllEval env xs → AllEval env ys → AllEval env (xs ++ ys)
  | [], _, _, h => h
  | _ :: _, _, hx, hy => ⟨hx.1, allEval_append hx.2 hy⟩

theorem rowsOk_append : ∀ {xs ys : List Row}, RowsOk env xs → RowsOk env ys → RowsOk env (xs ++ ys)
  | [], _, _, h => h
  | _ :: _, _, hx, hy => ⟨hx.1, rowsOk_append hx.2 hy⟩

/-! Linear algebra on coefficient lists -/

theorem evalV_addV : ∀ (a b e : List Int), evalV (addV a b) e = evalV a e + evalV b e
  | [], _, _ => (Int.zero_add _).symm
  | _ :: _, [], _ => (Int.add_zero _).symm
  | x :: xs, y :: ys, e => by
    show (x + y) * hd e + evalV (addV xs ys) (tl e) = (x * hd e + evalV xs (tl e)) + (y * hd e + evalV ys (tl e))
    rw [evalV_addV xs ys, Int.add_mul]; omega

theorem evalV_scaleV (m : Int) : ∀ (a e : List Int), evalV (scaleV m a) e = m * evalV a e
  | [], _ => (Int.mul_zero _).symm
  | k :: ks, e => by
    show m * k * hd e + evalV (scaleV m ks) (tl e) = m * (k * hd e + evalV ks (tl e))
    rw [evalV_scaleV m ks, Int.mul_add, Int.mul_assoc]

theorem evalV_single (k : Int) : ∀ (a : Nat) (e : List Int), evalV (single k a) e = k * nthD e a 0
  | 0, [] => Int.add_zero _
  | 0, _ :: _ => Int.add_zero _
  | n + 1, [] => by
    show 0 * 0 + evalV (single k n) [] = k * 0
    rw [evalV_single k n []]; show 0 * 0 + k * 0 = k * 0; omega
  | n + 1, _ :: xs => by
    show 0 * _ + evalV (single k n) xs = _
    rw [evalV_single k n xs, Int.zero_mul, Int.zero_add]; rfl

theorem foldl_eval : ∀ (ts : List (Int × Nat)) (c : Int),
    ts.foldl (fun acc t => acc + t.1 * nthD env t.2 0) c = c + evalV (toV ts) env
  | [], c => (Int.add_zero c).symm
  | (k, a) :: ts, c => by
    show ts.foldl _ (c + k * nthD env a 0) = c + evalV (addV (single k a) (toV ts)) env
    rw [foldl_eval ts, evalV_addV, evalV_single]; omega

theorem Lin.eval_eq (l : Lin) : l.eval env = l.c0 + evalV (toV l.ts) env := foldl_eval env l.ts l.c0

theorem evalV_divV : ∀ (v e : List Int) (d : Nat), d ∣ gcdV v → (d : Int) * evalV (divV d v) e = evalV v e
  | [], _, _, _ => Int.mul_zero _
  | k :: ks, e, d, h => by
    have h1 : (d : Int) ∣ k := Int.ofNat_dvd_left.2 (Nat.dvd_trans h (Nat.gcd_dvd_left _ _))
    have h2 := evalV_divV ks (tl e) d (Nat.dvd_trans h (Nat.gcd_dvd_right _ _))
    show (d : Int) * (k / d * hd e + evalV (divV d ks) (tl e)) = k * hd e + evalV ks (tl e)
    rw [Int.mul_add, h2, ← Int.mul_assoc, Int.mul_ediv_cancel' h1]

theorem norm_ok (r : Row) (h : RowOk env r) : RowOk env (norm r) := by
  unfold norm normWith
  cases hg : Nat.blt 1 (gcdV r.2)
  · exact h
  · have hg' : (1 : Int) < (gcdV r.2 : Int) := by have := Eq.mp Nat.blt_eq hg; omega
    have hs := evalV_divV r.2 env (gcdV r.2) (Nat.dvd_refl _)
    unfold RowOk at h ⊢
    show -((-r.1) / (gcdV r.2 : Int)) + evalV (divV (gcdV r.2) r.2) env ≤ 0
    generalize evalV (divV (gcdV r.2) r.2) env = S at hs ⊢
    generalize (gcdV r.2 : Int) = g at hs hg' ⊢
    have hg0 : 0 < g := by omega
    have : S ≤ -r.1 / g := (Int.le_ediv_iff_mul_le hg0).2 (by rw [Int.mul_comm]; omega)
    omega

theorem subR_eval (a b : Lin) (e : Int) :
    (subR a b e).1 + evalV (subR a b e).2 env = a.eval env - b.eval env + e := by
  show a.c0 - b.c0 + e + evalV (addV (toV a.ts) (scaleV (-1) (toV b.ts))) env = _
  rw [evalV_addV, evalV_scaleV, Lin.eval_eq, Lin.eval_eq]; omega

theorem diff_ok (a b : Lin) (e : Int) (h : a.eval env - b.eval env + e ≤ 0) : RowOk env (diff a b e) :=
  norm_ok env _ (by unfold RowOk; rw [subR_eval]; exact h)

theorem comb_ok (ma mb : Nat) (ra rb : Row) (ha : RowOk env ra) (hb : RowOk env rb) :
    RowOk env (comb ma ra mb rb) := by
  apply norm_ok
  unfold RowOk at *
  show (ma : Int) * ra.1 + mb * rb.1 + evalV (addV (scaleV ma ra.2) (scaleV mb rb.2)) env ≤ 0
  rw [evalV_addV, evalV_scaleV, evalV_scaleV]
  have h1 := Int.mul_nonpos_of_nonneg_of_nonpos (Int.natCast_nonneg ma) ha
  have h2 := Int.mul_nonpos_of_nonneg_of_nonpos (Int.natCast_nonneg mb) hb
  rw [Int.mul_add] at h1 h2
  omega

theorem allZero_eval : ∀ {v : List Int} (e : List Int), allZero v = true → evalV v e = 0
  | [], _, _ => rfl
  | k :: ks, e, h => by
    have h' := Bool.and_eq_true _ _ ▸ h
    show k * hd e + evalV ks (tl e) = 0
    rw [(isZero_iff k).1 h'.1, allZero_eval (tl e) h'.2, Int.zero_mul]; rfl

/-! Rows of propositions -/

theorem relRows_ok : ∀ (op : Op) (a b : Lin), (F.rel op a b).eval env → RowsOk env (relRows op a b)
  | .le, a, b, h => ⟨diff_ok env a b 0 (by change _ ≤ _ at h; omega), trivial⟩
  | .lt, a, b, h => ⟨diff_ok env a b 1 (by change _ < _ at h; omega), trivial⟩
  | .ge, a, b, h => ⟨diff_ok env b a 0 (by change _ ≥ _ at h; omega), trivial⟩
  | .gt, a, b, h => ⟨diff_ok env b a 1 (by change _ > _ at h; omega), trivial⟩
  | .eq, a, b, h => ⟨diff_ok env a b 0 (by change _ = _ at h; omega),
      diff_ok env b a 0 (by change _ = _ at h; omega), trivial⟩
  | .ne, _, _, _ => trivial

theorem negOp_eval : ∀ (op : Op) (a b : Lin), (F.rel (negOp op) a b).eval env ↔ ¬ (F.rel op a b).eval env
  | .eq, _, _ => Iff.rfl
  | .ne, _, _ => Classical.not_not.symm
  | .lt, _, _ => Int.not_lt.symm
  | .ge, _, _ => Int.not_le.symm
  | .le, _, _ => Int.not_le.symm
  | .gt, _, _ => Int.not_lt.symm

theorem rowsOf_ok : ∀ (p : F), p.eval env → RowsOk env (rowsOf p)
  | .and p q, h => rowsOk_append env (rowsOf_ok p h.1) (rowsOf_ok q h.2)
  | .not (.rel op a b), h => relRows_ok env _ a b ((negOp_eval env op a b).2 h)
  | .rel op a b, h => relRows_ok env op a b h
  | .tt, _ | .ff, _ | .or _ _, _ | .not .tt, _ | .not .ff, _ | .not (.and _ _), _
  | .not (.or _ _), _ | .not (.not _), _ => trivial

theorem isTT_ok {p : F} (h : isTT p = true) : p.eval env := by
  cases p <;> cases h; exact trivial

theorem isFF_ok {p : F} (h : isFF p = true) : ¬ p.eval env := by
  cases p <;> cases h; exact id

theorem vacuous_ok : ∀ (p : F), vacuous p = true → ¬ p.eval env
  | .ff, _ => id
  | .not _, h => fun hn => hn (isTT_ok env h)
  | .and p q, h => fun hp =>
    ((Bool.or_eq_true _ _).mp h).elim (fun h => vacuous_ok p h hp.1) (fun h => vacuous_ok q h hp.2)
  | .tt, h | .rel _ _ _, h | .or _ _, h => nomatch h

theorem mkNot_eval : ∀ (p : F), (mkNot p).eval env ↔ ¬ p.eval env
  | .not _ => Classical.not_not.symm
  | .tt | .ff | .rel _ _ _ | .and _ _ | .or _ _ => Iff.rfl

theorem opConst_ok : ∀ (op : Op) (a b : Lin) (c : Int), opConst op c = true →
    c = a.eval env - b.eval env → (F.rel op a b).eval env
  | .eq, _, _, c, h, he => by have := (isZero_iff c).1 h; show _ = _; omega
  | .lt, _, _, c, h, he => by have := (isNeg_iff c).1 h; show _ < _; omega
  | .gt, _, _, c, h, he => by have := (isPos_iff c).1 h; show _ > _; omega
  | .ne, _, _, c, h, he => by
    have := (Bool.or_eq_true _ _).mp h
    rw [isPos_iff, isNeg_iff] at this
    show _ ≠ _; omega
  | .le, _, _, c, h, he => by
    have := (Bool.or_eq_true _ _).mp h
    rw [isNeg_iff, isZero_iff] at this
    show _ ≤ _; omega
  | .ge, _, _, c, h, he => by
    have := (Bool.or_eq_true _ _).mp h
    rw [isPos_iff, isZero_iff] at this
    show _ ≥ _; omega

theorem immTrue_ok : ∀ (g : F), immTrue g = true → g.eval env
  | .tt, _ => trivial
  | .not _, h => isFF_ok env h
  | .and p q, h =>
    have h := (Bool.and_eq_true _ _).mp h
    ⟨immTrue_ok p h.1, immTrue_ok q h.2⟩
  | .or p q, h => ((Bool.or_eq_true _ _).mp h).elim (fun h => Or.inl (immTrue_ok p h))
      (fun h => Or.inr (immTrue_ok q h))
  | .rel op a b, h => by
    have h := (Bool.and_eq_true _ _).mp h
    have he := subR_eval env a b 0
    rw [allZero_eval env h.1] at he
    exact opConst_ok env op a b _ h.2 (by omega)

/-! Fourier-Motzkin -/

theorem inputRows_ok (hs : List F) (hH : AllEval env hs) :
    ∀ (is : List (Nat × Nat)), RowsOk env (inputRows hs is)
  | [] => trivial
  | (i, k) :: is => ⟨rowAt_ok env k (rowsOf_ok env _ (nthD_eval env i hH)), inputRows_ok hs hH is⟩

theorem runSteps_ok : ∀ (rows : List Row) (st : List (Nat × Nat × Nat × Nat)),
    RowsOk env rows → RowsOk env (runSteps rows st)
  | _, [], h => h
  | _, (a, b, ma, mb) :: st, h => runSteps_ok _ st (rowsOk_append env h
      ⟨comb_ok env ma mb _ _ (rowAt_ok env a h) (rowAt_ok env b h), trivial⟩)

theorem fmCheck_ok (hs : List F) (is : List (Nat × Nat)) (st : List (Nat × Nat × Nat × Nat))
    (hH : AllEval env hs) (h : fmCheck hs is st = true) : False := by
  have hr := rowAt_ok env ((runSteps (inputRows hs is) st).length - 1)
    (runSteps_ok env _ st (inputRows_ok env hs hH is))
  have h : badRow (rowAt (runSteps (inputRows hs is) st) ((runSteps (inputRows hs is) st).length - 1)) = true := h
  generalize rowAt _ _ = r at hr h
  have h := (Bool.and_eq_true _ _).mp h
  have := (isPos_iff _).1 h.2
  unfold RowOk at hr
  rw [allZero_eval env h.1] at hr
  omega

/-! The certificate walk -/

theorem optAll_true {α : Type} : ∀ {o : Option α} {f : α → Bool}, optAll o f = true → ∃ a, o = some a ∧ f a = true
  | some a, _, h => ⟨a, rfl, h⟩

-- `cases p <;> cases h` is far cheaper to elaborate than a term-mode match
-- whose impossible cases Lean discharges itself.
theorem andParts_eval {p a b : F} (h : andParts p = some (a, b)) : (p.eval env ↔ a.eval env ∧ b.eval env) := by
  cases p <;> cases h; exact Iff.rfl

theorem orParts_eval {p a b : F} (h : orParts p = some (a, b)) : (p.eval env ↔ a.eval env ∨ b.eval env) := by
  cases p <;> cases h; exact Iff.rfl

theorem notOr_ok {p a b : F} (h : notOr p = some (a, b)) (hp : ¬ p.eval env) : a.eval env ∧ b.eval env := by
  cases p <;> cases h
  exact ⟨(mkNot_eval env _).2 (fun h => hp (Or.inl h)), (mkNot_eval env _).2 (fun h => hp (Or.inr h))⟩

theorem notOrParts_ok {p a b : F} (h : notOrParts p = some (a, b)) (hp : p.eval env) : a.eval env ∧ b.eval env := by
  cases p with
  | not p => exact notOr_ok env h hp
  | _ => cases h

theorem eqOp_ok {op : Op} {a b x y : Lin} (h : eqOp op a b = some (x, y)) :
    ((F.rel op a b).eval env ↔ x.eval env = y.eval env) := by
  cases op <;> cases h; exact Iff.rfl

theorem neOp_ok {op : Op} {a b x y : Lin} (h : neOp op a b = some (x, y)) :
    ((F.rel op a b).eval env ↔ x.eval env ≠ y.eval env) := by
  cases op <;> cases h; exact Iff.rfl

theorem eqParts_ok {g : F} {a b : Lin} (h : eqParts g = some (a, b)) : (g.eval env ↔ a.eval env = b.eval env) := by
  cases g with
  | rel => exact eqOp_ok env h
  | _ => cases h

theorem neRel_ok {g : F} {a b : Lin} (h : neRel g = some (a, b)) (hn : a.eval env ≠ b.eval env) : g.eval env := by
  cases g with
  | rel => exact (neOp_ok env h).2 hn
  | _ => cases h

theorem neParts_ok {p : F} {a b : Lin} (h : neParts p = some (a, b)) (hp : p.eval env) : a.eval env ≠ b.eval env := by
  cases p with
  | rel => exact (neOp_ok env h).1 hp
  | not => exact fun he => hp ((eqParts_ok env h).2 he)
  | _ => cases h

theorem pushNot1_ok {p g' : F} {k : Nat} (h : pushNot1 p = some (k, g')) (hg : g'.eval env) : ¬ p.eval env := by
  cases p <;> cases h
  case tt => exact hg.elim
  case rel op a b => exact (negOp_eval env op a b).1 hg
  case and p q =>
    exact fun hpq => hg.elim (fun h => (mkNot_eval env p).1 h hpq.1) (fun h => (mkNot_eval env q).1 h hpq.2)
  case or p q => exact fun hpq => hpq.elim ((mkNot_eval env p).1 hg.1) ((mkNot_eval env q).1 hg.2)
  case not => exact fun hn => hn hg

theorem pushNot_ok {g g' : F} {k : Nat} (h : pushNot g = some (k, g')) (hg : g'.eval env) : g.eval env := by
  cases g with
  | not => exact pushNot1_ok env h hg
  | _ => cases h

theorem check_ok : ∀ (c : Cert) (hs : List F) (g : F), check hs g c = true → AllEval env hs → g.eval env
  | .triv, _, g, h, _ => immTrue_ok env g h
  | .vac i, hs, _, h, hH => absurd (nthD_eval env i hH) (vacuous_ok env _ h)
  | .hAnd i c, hs, g, h, hH => by
    obtain ⟨⟨p, q⟩, hp, h⟩ := optAll_true h
    have := (andParts_eval env hp).1 (nthD_eval env i hH)
    exact check_ok c _ g h (allEval_append env (allEval_setAt env hH this.1) (ys := [q]) ⟨this.2, trivial⟩)
  | .hNotOr i c, hs, g, h, hH => by
    obtain ⟨⟨p, q⟩, hp, h⟩ := optAll_true h
    have := notOrParts_ok env hp (nthD_eval env i hH)
    exact check_ok c _ g h (allEval_append env (allEval_setAt env hH this.1) (ys := [q]) ⟨this.2, trivial⟩)
  | .hOr i c1 c2, hs, g, h, hH => by
    obtain ⟨⟨p, q⟩, hp, h⟩ := optAll_true h
    have h := (Bool.and_eq_true _ _).mp h
    exact ((orParts_eval env hp).1 (nthD_eval env i hH)).elim
      (fun hq => check_ok c1 _ g h.1 (allEval_setAt env hH hq))
      (fun hq => check_ok c2 _ g h.2 (allEval_setAt env hH hq))
  | .hNe i c1 c2, hs, g, h, hH => by
    obtain ⟨⟨a, b⟩, hp, h⟩ := optAll_true h
    have h := (Bool.and_eq_true _ _).mp h
    exact (Int.lt_or_gt_of_ne (neParts_ok env hp (nthD_eval env i hH))).elim
      (fun hq => check_ok c1 _ g h.1 (allEval_setAt env hH (p := .rel .lt a b) hq))
      (fun hq => check_ok c2 _ g h.2 (allEval_setAt env hH (p := .rel .gt a b) hq))
  | .gAnd c1 c2, hs, g, h, hH => by
    obtain ⟨⟨p, q⟩, hp, h⟩ := optAll_true h
    have h := (Bool.and_eq_true _ _).mp h
    exact (andParts_eval env hp).2 ⟨check_ok c1 _ _ h.1 hH, check_ok c2 _ _ h.2 hH⟩
  | .gOrL c, hs, g, h, hH => by
    obtain ⟨⟨p, q⟩, hp, h⟩ := optAll_true h
    exact (orParts_eval env hp).2 (Or.inl (check_ok c _ _ h hH))
  | .gOrR c, hs, g, h, hH => by
    obtain ⟨⟨p, q⟩, hp, h⟩ := optAll_true h
    exact (orParts_eval env hp).2 (Or.inr (check_ok c _ _ h hH))
  | .gEq c1 c2, hs, g, h, hH => by
    obtain ⟨⟨a, b⟩, hp, h⟩ := optAll_true h
    have h := (Bool.and_eq_true _ _).mp h
    exact (eqParts_ok env hp).2 (Int.le_antisymm (check_ok c1 _ _ h.1 hH) (check_ok c2 _ _ h.2 hH))
  | .gNeLt c, hs, g, h, hH => by
    obtain ⟨⟨a, b⟩, hp, h⟩ := optAll_true h
    exact neRel_ok env hp (Int.ne_of_lt (check_ok c _ _ h hH))
  | .gNeGt c, hs, g, h, hH => by
    obtain ⟨⟨a, b⟩, hp, h⟩ := optAll_true h
    exact neRel_ok env hp (Int.ne_of_gt (check_ok c _ _ h hH))
  | .gNotNot c, hs, g, h, hH | .gNotAnd c, hs, g, h, hH | .gNotOr c, hs, g, h, hH
  | .gNotTT c, hs, g, h, hH | .gNotRel c, hs, g, h, hH => by
    obtain ⟨⟨k, g'⟩, hp, h⟩ := optAll_true h
    exact pushNot_ok env hp (check_ok c _ _ ((Bool.and_eq_true _ _).mp h).2 hH)
  | .fm u is st, hs, g, h, hH => by
    cases u
    · exact (fmCheck_ok env hs is st hH h).elim
    · exact Classical.byContradiction fun hn =>
        fmCheck_ok env _ is st (allEval_append env hH (ys := [.not g]) ⟨hn, trivial⟩) h

/-! Facts -/

theorem atomsOk_nthD : ∀ (xs : List Int) (as : List Atom) (q : Nat),
    AtomsOkAux env xs as → AtomOk env (nthD xs q 0) (nthD as q .var)
  | [], [], _, _ => rfl
  | _ :: _, _ :: _, 0, h => h.1
  | _ :: xs, _ :: as, q + 1, h => atomsOk_nthD xs as q h.2

theorem linEq_eq : ∀ {xs ys : List (Int × Nat)}, linEq xs ys = true → xs = ys
  | [], [], _ => rfl
  | (k, a) :: xs, (k', a') :: ys, h => by
    have h := (Bool.and_eq_true _ _).mp h
    have h1 := (Bool.and_eq_true _ _).mp h.1
    have hk := (isZero_iff _).1 h1.1
    rw [Nat.eq_of_beq_eq_true h1.2, linEq_eq h.2, (by omega : k = k')]

theorem divFact_ok (q r : Nat) (atoms : List Atom) (hA : AtomsOk env atoms) :
    (divFact q r (nthD atoms q .var) (nthD atoms r .var)).eval env := by
  have e1 := atomsOk_nthD env env atoms q hA
  have e2 := atomsOk_nthD env env atoms r hA
  generalize nthD atoms q .var = x at e1 ⊢
  generalize nthD atoms r .var = y at e2 ⊢
  cases x with
  | var | tmod _ _ => exact trivial
  | tdiv b d =>
    cases y with
    | var | tdiv _ _ => exact trivial
    | tmod b' d' =>
      show F.eval env (bif sameDiv b d b' d' then divSem b d q r else .tt)
      cases hs : sameDiv b d b' d'
      · exact trivial
      · have hs := (Bool.and_eq_true _ _).mp hs
        have hs1 := (Bool.and_eq_true _ _).mp hs.1
        have hs2 := (Bool.and_eq_true _ _).mp hs1.1
        have hd := (isPos_iff d).1 hs.2
        have hdd := (isZero_iff _).1 hs1.2
        have hc0 := (isZero_iff _).1 hs2.1
        have hb : b' = b := by
          have ht := linEq_eq hs2.2
          have hc : b.c0 = b'.c0 := by omega
          cases b; cases b'; dsimp only at ht hc; rw [ht, hc]
        have hd' : d' = d := by omega
        subst hb hd'
        change nthD env q 0 = Int.tdiv (b'.eval env) d' at e1
        change nthD env r 0 = Int.tmod (b'.eval env) d' at e2
        have hm := Int.mul_tdiv_add_tmod (b'.eval env) d'
        have h1 := Int.tmod_nonneg d' (a := b'.eval env)
        have h2 := Int.tmod_lt_of_pos (b'.eval env) hd
        have h3 := Int.neg_tmod (b'.eval env) d'
        have h4 := Int.tmod_nonneg d' (a := -b'.eval env)
        have h5 := Int.tmod_lt_of_pos (-b'.eval env) hd
        show F.eval env (divSem b' d' q r)
        simp only [divSem, F.eval]
        generalize b'.eval env = B at *
        simp only [Lin.eval, List.foldl]
        rw [e1, e2]
        generalize Int.tdiv B d' = Q at *
        generalize Int.tmod B d' = R at *
        rw [h3] at h4 h5
        omega

theorem factsF_ok (atoms : List Atom) (hA : AtomsOk env atoms) :
    ∀ (fs : List Fact), LensOk env fs → AllEval env (factsF atoms fs)
  | [], _ => trivial
  | .len i :: fs, hL => And.intro (by change (0 : Int) + 1 * nthD env i 0 ≥ 0; have := hL.1; omega)
      (factsF_ok atoms hA fs hL.2)
  | .div q r :: fs, hL => ⟨divFact_ok env q r atoms hA, factsF_ok atoms hA fs hL⟩

end Sound

theorem sound (env : List Int) (atoms : List Atom) (hs : List F) (facts : List Fact)
    (g : F) (c : Cert) (hc : checkRoot atoms hs facts g c = true)
    (hA : AtomsOk env atoms) (hL : LensOk env facts) (hH : AllEval env hs) : g.eval env :=
  check_ok env c _ g hc (allEval_append env hH (factsF_ok env atoms hA facts hL))

/-! ### The source tie: P over leaf slots against the prover's goal

A VC's source predicate P (proof_export.honk lean_expr) is reflected as a
`PF` over leaf slots whose `eval` is definitionally P's text, each leaf a
`Lin` over env (its value) and each bool leaf a `Bool` the export writes as
`decide …`. `tie` substitutes the leaves' values, normalizes each side of a
relation to a row over env, and checks that P has the goal's shape with each
relation equivalent; `tied` proves P from the goal's certificate. -/

inductive PE
  | leaf (i : Nat) | lit (c : Int)
  | add (a b : PE) | sub (a b : PE) | mul (a b : PE) | neg (a : PE)
  | tdiv (a b : PE) | tmod (a b : PE) | emod (a b : PE)

inductive PF
  | tt | ff
  | bleaf (i : Nat)
  | rel (op : Op) (a b : PE)
  | and (p q : PF) | or (p q : PF) | not (p : PF)

noncomputable def opRel : Op → Int → Int → Prop
  | .eq, x, y => x = y
  | .ne, x, y => x ≠ y
  | .lt, x, y => x < y
  | .le, x, y => x ≤ y
  | .gt, x, y => x > y
  | .ge, x, y => x ≥ y

noncomputable def PE.eval (env : List Int) (ls : List Lin) : PE → Int
  | .leaf i => (nthD ls i ⟨0, []⟩).eval env
  | .lit c => c
  | .add a b => a.eval env ls + b.eval env ls
  | .sub a b => a.eval env ls - b.eval env ls
  | .mul a b => a.eval env ls * b.eval env ls
  | .neg a => - a.eval env ls
  | .tdiv a b => Int.tdiv (a.eval env ls) (b.eval env ls)
  | .tmod a b => Int.tmod (a.eval env ls) (b.eval env ls)
  | .emod a b => a.eval env ls % b.eval env ls

noncomputable def PF.eval (env : List Int) (ls : List Lin) (bs : List Bool) : PF → Prop
  | .tt => True
  | .ff => False
  | .bleaf i => nthD bs i false = true
  | .rel op a b => opRel op (a.eval env ls) (b.eval env ls)
  | .and p q => p.eval env ls bs ∧ q.eval env ls bs
  | .or p q => p.eval env ls bs ∨ q.eval env ls bs
  | .not p => ¬ p.eval env ls bs

/-- Each bool leaf's value against its proposition over env; an Int slot is
`false` against `.ff`. -/
noncomputable def BoolsOk (env : List Int) : List Bool → List F → Prop
  | [], [] => True
  | b :: bs, f :: fs => (b = true ↔ f.eval env) ∧ BoolsOk env bs fs
  | _, _ => False

theorem noB (env : List Int) : false = true ↔ F.eval env .ff := ⟨Bool.noConfusion, False.elim⟩

/-! Terms as rows `c + Σ v[i] * env[i]` -/

noncomputable def nAdd (a b : Row) : Row := ⟨a.1 + b.1, addV a.2 b.2⟩
noncomputable def nScale (k : Int) (a : Row) : Row := ⟨k * a.1, scaleV k a.2⟩
noncomputable def nSub (a b : Row) : Row := nAdd a (nScale (-1) b)
noncomputable def nOf (l : Lin) : Row := ⟨l.c0, toV l.ts⟩
noncomputable def nEq (a b : Row) : Bool := allZero (nSub a b).2 && isZero (nSub a b).1

noncomputable def atomIs (m : Bool) (n : Row) (d : Int) : Atom → Bool
  | .var => false
  | .tdiv b d' => !m && intEq d d' && nEq (nOf b) n
  | .tmod b d' => m && intEq d d' && nEq (nOf b) n

/-- The first atom that is the quotient (m false) or remainder of n by d. -/
noncomputable def findAtom (m : Bool) (n : Row) (d : Int) : List Atom → Option Nat
  | [] => none
  | a :: as => bif atomIs m n d a then some 0 else (findAtom m n d as).map Nat.succ

noncomputable def divN (atoms : List Atom) (m : Bool) (a b : Row) : Option Row :=
  bif allZero b.2 then
    (bif allZero a.2 then some ⟨bif m then Int.tmod a.1 b.1 else Int.tdiv a.1 b.1, []⟩
     else (findAtom m a b.1 atoms).map fun j => ⟨0, single 1 j⟩)
  else none

noncomputable def mulN (a b : Row) : Option Row :=
  bif allZero a.2 then some (nScale a.1 b) else bif allZero b.2 then some (nScale b.1 a) else none

/-- An unsigned operation's wrap `% 2^n`, of constants only. -/
noncomputable def emodN (a b : Row) : Option Row :=
  bif allZero a.2 && allZero b.2 then some ⟨a.1 % b.1, []⟩ else none

noncomputable def bind2 (x y : Option Row) (f : Row → Row → Option Row) : Option Row :=
  match x with
  | some a => match y with
    | some b => f a b
    | none => none
  | none => none

noncomputable def normE (atoms : List Atom) (ls : List Lin) : PE → Option Row
  | .leaf i => some (nOf (nthD ls i ⟨0, []⟩))
  | .lit c => some ⟨c, []⟩
  | .add a b => bind2 (normE atoms ls a) (normE atoms ls b) fun x y => some (nAdd x y)
  | .sub a b => bind2 (normE atoms ls a) (normE atoms ls b) fun x y => some (nSub x y)
  | .mul a b => bind2 (normE atoms ls a) (normE atoms ls b) mulN
  | .neg a => bind2 (normE atoms ls a) (some ⟨0, []⟩) fun x _ => some (nScale (-1) x)
  | .tdiv a b => bind2 (normE atoms ls a) (normE atoms ls b) (divN atoms false)
  | .tmod a b => bind2 (normE atoms ls a) (normE atoms ls b) (divN atoms true)
  | .emod a b => bind2 (normE atoms ls a) (normE atoms ls b) emodN

/-! Relations: `op a b` is `r = 0`, `r ≠ 0` or `r ≤ 0` by its class -/

noncomputable def opCls : Op → Nat
  | .eq => 0 | .ne => 1 | _ => 2

noncomputable def relN : Op → Row → Row → Row
  | .le, a, b => nSub a b
  | .lt, a, b => nSub (nAdd a ⟨1, []⟩) b
  | .ge, a, b => nSub b a
  | .gt, a, b => nSub (nAdd b ⟨1, []⟩) a
  | .eq, a, b => nSub a b
  | .ne, a, b => nSub a b

noncomputable def sameRel (op : Op) (a b : Row) (op' : Op) (a' b' : Row) : Bool :=
  Nat.beq (opCls op) (opCls op') && (nEq (relN op a b) (relN op' a' b')
    || (Nat.blt (opCls op) 2 && nEq (relN op a b) (nScale (-1) (relN op' a' b'))))

/-! Propositions over env with the same connectives and equivalent relations, for a bool leaf -/

noncomputable def relParts : F → Option (Op × Lin × Lin)
  | .rel op a b => some (op, a, b)
  | _ => none

noncomputable def notParts : F → Option F
  | .not p => some p
  | _ => none

noncomputable def fEq : F → F → Bool
  | .tt, g => isTT g
  | .ff, g => isFF g
  | .rel op a b, g => optAll (relParts g) fun r => sameRel op (nOf a) (nOf b) r.1 (nOf r.2.1) (nOf r.2.2)
  | .and p q, g => optAll (andParts g) fun pq => fEq p pq.1 && fEq q pq.2
  | .or p q, g => optAll (orParts g) fun pq => fEq p pq.1 && fEq q pq.2
  | .not p, g => optAll (notParts g) fun g' => fEq p g'

noncomputable def tie (atoms : List Atom) (ls : List Lin) (bfs : List F) : PF → F → Bool
  | .tt, g => isTT g
  | .ff, g => isFF g
  | .bleaf i, g => fEq (nthD bfs i .ff) g
  | .rel op a b, g => optAll (relParts g) fun r => optAll (normE atoms ls a) fun x =>
      optAll (normE atoms ls b) fun y => sameRel op x y r.1 (nOf r.2.1) (nOf r.2.2)
  | .and p q, g => optAll (andParts g) fun pq => tie atoms ls bfs p pq.1 && tie atoms ls bfs q pq.2
  | .or p q, g => optAll (orParts g) fun pq => tie atoms ls bfs p pq.1 && tie atoms ls bfs q pq.2
  | .not p, g => optAll (notParts g) fun g' => tie atoms ls bfs p g'

/-! Soundness of the tie -/

section Tie
variable (env : List Int)

noncomputable def rowV (r : Row) : Int := r.1 + evalV r.2 env

theorem rowV_nAdd (a b : Row) : rowV env (nAdd a b) = rowV env a + rowV env b := by
  show a.1 + b.1 + evalV (addV a.2 b.2) env = (a.1 + evalV a.2 env) + (b.1 + evalV b.2 env)
  rw [evalV_addV, Int.add_assoc, Int.add_left_comm b.1, ← Int.add_assoc]

theorem rowV_nScale (k : Int) (a : Row) : rowV env (nScale k a) = k * rowV env a := by
  show k * a.1 + evalV (scaleV k a.2) env = k * (a.1 + evalV a.2 env)
  rw [evalV_scaleV, Int.mul_add]

theorem rowV_nSub (a b : Row) : rowV env (nSub a b) = rowV env a - rowV env b := by
  unfold nSub; rw [rowV_nAdd, rowV_nScale, Int.neg_one_mul, ← Int.sub_eq_add_neg]

theorem rowV_nOf (l : Lin) : rowV env (nOf l) = l.eval env := (Lin.eval_eq env l).symm

theorem rowV_const {a : Row} (h : allZero a.2 = true) : rowV env a = a.1 := by
  unfold rowV; rw [allZero_eval env h, Int.add_zero]

theorem nEq_ok {a b : Row} (h : nEq a b = true) : rowV env a = rowV env b := by
  have h := (Bool.and_eq_true _ _).mp h
  have h1 := rowV_const env h.1
  rw [rowV_nSub, (isZero_iff _).1 h.2] at h1
  exact Int.eq_of_sub_eq_zero h1

theorem bind2_some {x y : Option Row} {f : Row → Row → Option Row} {r : Row} :
    bind2 x y f = some r → ∃ a b, x = some a ∧ y = some b ∧ f a b = some r := by
  cases x with
  | none => intro h; cases h
  | some a => cases y with
    | none => intro h; cases h
    | some b => intro h; exact ⟨a, b, rfl, rfl, h⟩

theorem findAtom_ok {m : Bool} {n : Row} {d : Int} : ∀ {as : List Atom} {j : Nat},
    findAtom m n d as = some j → atomIs m n d (nthD as j .var) = true
  | [], _, h => by cases h
  | a :: as, j, h => by
    unfold findAtom at h
    cases ha : atomIs m n d a
    · rw [ha] at h
      cases hf : findAtom m n d as with
      | none => rw [hf] at h; cases h
      | some k => rw [hf] at h; cases h; exact findAtom_ok (as := as) hf
    · rw [ha] at h; cases h; exact ha

theorem atomIs_ok (atoms : List Atom) (hA : AtomsOk env atoms) {m : Bool} {n : Row} {d : Int} {j : Nat}
    (h : atomIs m n d (nthD atoms j .var) = true) :
    nthD env j 0 = (bif m then Int.tmod (rowV env n) d else Int.tdiv (rowV env n) d) := by
  have e := atomsOk_nthD env env atoms j hA
  generalize nthD atoms j .var = a at e h
  cases a with
  | var => cases h
  | tdiv b d' =>
    cases m with
    | true => cases h
    | false =>
      have h := (Bool.and_eq_true _ _).mp h
      have hb := nEq_ok env h.2
      rw [rowV_nOf] at hb
      rw [e, hb, Int.eq_of_sub_eq_zero ((isZero_iff _).1 ((Bool.and_eq_true _ _).mp h.1).2)]; rfl
  | tmod b d' =>
    cases m with
    | false => cases h
    | true =>
      have h := (Bool.and_eq_true _ _).mp h
      have hb := nEq_ok env h.2
      rw [rowV_nOf] at hb
      rw [e, hb, Int.eq_of_sub_eq_zero ((isZero_iff _).1 ((Bool.and_eq_true _ _).mp h.1).2)]; rfl

theorem divN_ok (atoms : List Atom) (hA : AtomsOk env atoms) (m : Bool) (a b r : Row)
    (h : divN atoms m a b = some r) :
    rowV env r = (bif m then Int.tmod (rowV env a) (rowV env b) else Int.tdiv (rowV env a) (rowV env b)) := by
  unfold divN at h
  cases hb : allZero b.2
  · rw [hb] at h; cases h
  · rw [hb] at h
    rw [rowV_const env hb]
    cases ha : allZero a.2
    · rw [ha] at h
      cases hf : findAtom m a b.1 atoms with
      | none => rw [hf] at h; cases h
      | some j =>
        rw [hf] at h; cases h
        have := atomIs_ok env atoms hA (findAtom_ok hf)
        show 0 + evalV (single 1 j) env = _
        rw [evalV_single, ← this]; omega
    · rw [ha] at h; cases h
      rw [rowV_const env ha]
      show _ + evalV [] env = _
      cases m <;> exact Int.add_zero _

theorem mulN_ok (a b r : Row) (h : mulN a b = some r) : rowV env r = rowV env a * rowV env b := by
  unfold mulN at h
  cases ha : allZero a.2
  · rw [ha] at h
    cases hb : allZero b.2
    · rw [hb] at h; cases h
    · rw [hb] at h; cases h; rw [rowV_nScale, rowV_const env hb, Int.mul_comm]
  · rw [ha] at h; cases h; rw [rowV_nScale, rowV_const env ha]

theorem emodN_ok (a b r : Row) (h : emodN a b = some r) : rowV env r = rowV env a % rowV env b := by
  unfold emodN at h
  cases hz : (allZero a.2 && allZero b.2)
  · rw [hz] at h; cases h
  · rw [hz] at h; cases h
    have hz := (Bool.and_eq_true _ _).mp hz
    rw [rowV_const env hz.1, rowV_const env hz.2]; exact Int.add_zero _

theorem normE_ok (atoms : List Atom) (ls : List Lin) (hA : AtomsOk env atoms) :
    ∀ (e : PE) (r : Row), normE atoms ls e = some r → e.eval env ls = rowV env r
  | .leaf i, r, h => by cases h; exact (rowV_nOf env _).symm
  | .lit c, r, h => by cases h; exact (Int.add_zero c).symm
  | .add a b, r, h => by
    obtain ⟨x, y, hx, hy, h⟩ := bind2_some h; cases h
    show _ + _ = _; rw [rowV_nAdd, normE_ok atoms ls hA a x hx, normE_ok atoms ls hA b y hy]
  | .sub a b, r, h => by
    obtain ⟨x, y, hx, hy, h⟩ := bind2_some h; cases h
    show _ - _ = _; rw [rowV_nSub, normE_ok atoms ls hA a x hx, normE_ok atoms ls hA b y hy]
  | .mul a b, r, h => by
    obtain ⟨x, y, hx, hy, h⟩ := bind2_some h
    show _ * _ = _; rw [mulN_ok env x y r h, normE_ok atoms ls hA a x hx, normE_ok atoms ls hA b y hy]
  | .neg a, r, h => by
    obtain ⟨x, y, hx, _, h⟩ := bind2_some h; cases h
    show - _ = _; rw [rowV_nScale, normE_ok atoms ls hA a x hx, Int.neg_one_mul]
  | .tdiv a b, r, h => by
    obtain ⟨x, y, hx, hy, h⟩ := bind2_some h
    show Int.tdiv _ _ = _
    rw [divN_ok env atoms hA false x y r h, normE_ok atoms ls hA a x hx, normE_ok atoms ls hA b y hy]; rfl
  | .tmod a b, r, h => by
    obtain ⟨x, y, hx, hy, h⟩ := bind2_some h
    show Int.tmod _ _ = _
    rw [divN_ok env atoms hA true x y r h, normE_ok atoms ls hA a x hx, normE_ok atoms ls hA b y hy]; rfl
  | .emod a b, r, h => by
    obtain ⟨x, y, hx, hy, h⟩ := bind2_some h
    show _ % _ = _
    rw [emodN_ok env x y r h, normE_ok atoms ls hA a x hx, normE_ok atoms ls hA b y hy]

noncomputable def clsP : Nat → Int → Prop
  | 0, r => r = 0
  | 1, r => r ≠ 0
  | _, r => r ≤ 0

theorem le_iff_sub (x y : Int) : x ≤ y ↔ x - y ≤ 0 := ⟨Int.sub_nonpos_of_le, Int.le_of_sub_nonpos⟩

theorem lt_iff_sub (x y : Int) : x < y ↔ x + 1 - y ≤ 0 := Int.lt_iff_add_one_le.trans (le_iff_sub _ _)

theorem relN_ok : ∀ (op : Op) (a b : Row),
    (opRel op (rowV env a) (rowV env b) ↔ clsP (opCls op) (rowV env (relN op a b)))
  | .le, a, b => by show _ ↔ rowV env (nSub a b) ≤ 0; rw [rowV_nSub]; exact le_iff_sub _ _
  | .ge, a, b => by show _ ↔ rowV env (nSub b a) ≤ 0; rw [rowV_nSub]; exact le_iff_sub _ _
  | .lt, a, b => by
    show _ ↔ rowV env (nSub (nAdd a ⟨1, []⟩) b) ≤ 0; rw [rowV_nSub, rowV_nAdd]; exact lt_iff_sub _ _
  | .gt, a, b => by
    show _ ↔ rowV env (nSub (nAdd b ⟨1, []⟩) a) ≤ 0; rw [rowV_nSub, rowV_nAdd]; exact lt_iff_sub _ _
  | .eq, a, b => by show _ ↔ rowV env (nSub a b) = 0; rw [rowV_nSub]; exact Int.sub_eq_zero.symm
  | .ne, a, b => by
    show _ ↔ rowV env (nSub a b) ≠ 0; rw [rowV_nSub]
    exact ⟨fun h h' => h (Int.eq_of_sub_eq_zero h'), fun h h' => h (Int.sub_eq_zero_of_eq h')⟩

theorem clsP_neg : ∀ (c : Nat) (r : Int), Nat.blt c 2 = true → (clsP c r ↔ clsP c (-1 * r))
  | 0, r, _ => by rw [Int.neg_one_mul]; exact Int.neg_eq_zero.symm
  | 1, r, _ => by rw [Int.neg_one_mul]; exact Int.neg_ne_zero.symm
  | _ + 2, _, h => by cases h

theorem sameRel_ok (op op' : Op) (a b a' b' : Row) (h : sameRel op a b op' a' b' = true) :
    (opRel op (rowV env a) (rowV env b) ↔ opRel op' (rowV env a') (rowV env b')) := by
  have h := (Bool.and_eq_true _ _).mp h
  have hc : opCls op = opCls op' := Nat.eq_of_beq_eq_true h.1
  rw [relN_ok env op, relN_ok env op', ← hc]
  cases (Bool.or_eq_true _ _).mp h.2 with
  | inl h => rw [nEq_ok env h]
  | inr h =>
    have h := (Bool.and_eq_true _ _).mp h
    rw [nEq_ok env h.2, rowV_nScale, ← clsP_neg _ _ h.1]

theorem relParts_eval {g : F} {r : Op × Lin × Lin} (h : relParts g = some r) :
    (g.eval env ↔ opRel r.1 (r.2.1.eval env) (r.2.2.eval env)) := by
  cases g <;> cases h; rename_i op a b; cases op <;> exact Iff.rfl

theorem notParts_eval {g g' : F} (h : notParts g = some g') : (g.eval env ↔ ¬ g'.eval env) := by
  cases g <;> cases h; exact Iff.rfl

theorem isTT_eq {g : F} (h : isTT g = true) : g = .tt := by cases g <;> cases h; rfl
theorem isFF_eq {g : F} (h : isFF g = true) : g = .ff := by cases g <;> cases h; rfl

theorem fEq_ok : ∀ (f g : F), fEq f g = true → (g.eval env ↔ f.eval env)
  | .tt, g, h => by rw [isTT_eq h]
  | .ff, g, h => by rw [isFF_eq h]
  | .rel op a b, g, h => by
    obtain ⟨r, hr, h⟩ := optAll_true h
    have h := sameRel_ok env op r.1 _ _ _ _ h
    rw [rowV_nOf, rowV_nOf, rowV_nOf, rowV_nOf] at h
    exact ((relParts_eval env hr).trans h.symm).trans (relParts_eval env (g := .rel op a b) rfl).symm
  | .and p q, g, h => by
    obtain ⟨⟨g1, g2⟩, hg, h⟩ := optAll_true h
    have h := (Bool.and_eq_true _ _).mp h
    rw [andParts_eval env hg, fEq_ok p g1 h.1, fEq_ok q g2 h.2]; exact Iff.rfl
  | .or p q, g, h => by
    obtain ⟨⟨g1, g2⟩, hg, h⟩ := optAll_true h
    have h := (Bool.and_eq_true _ _).mp h
    rw [orParts_eval env hg, fEq_ok p g1 h.1, fEq_ok q g2 h.2]; exact Iff.rfl
  | .not p, g, h => by
    obtain ⟨g', hg, h⟩ := optAll_true h
    rw [notParts_eval env hg, fEq_ok p g' h]; exact Iff.rfl

theorem boolsOk_nthD : ∀ (bs : List Bool) (fs : List F) (i : Nat),
    BoolsOk env bs fs → (nthD bs i false = true ↔ (nthD fs i .ff).eval env)
  | [], [], _, _ => noB env
  | _ :: _, _ :: _, 0, h => h.1
  | _ :: bs, _ :: fs, i + 1, h => boolsOk_nthD bs fs i h.2

theorem tie_ok (atoms : List Atom) (ls : List Lin) (bs : List Bool) (bfs : List F)
    (hA : AtomsOk env atoms) (hB : BoolsOk env bs bfs) :
    ∀ (p : PF) (g : F), tie atoms ls bfs p g = true → (g.eval env ↔ p.eval env ls bs)
  | .tt, g, h => by rw [isTT_eq h]; exact Iff.rfl
  | .ff, g, h => by rw [isFF_eq h]; exact Iff.rfl
  | .bleaf i, g, h => (fEq_ok env _ g h).trans (boolsOk_nthD env bs bfs i hB).symm
  | .rel op a b, g, h => by
    obtain ⟨r, hr, h⟩ := optAll_true h
    obtain ⟨x, hx, h⟩ := optAll_true h
    obtain ⟨y, hy, h⟩ := optAll_true h
    rw [relParts_eval env hr, ← rowV_nOf env, ← rowV_nOf env]
    show _ ↔ opRel op (a.eval env ls) (b.eval env ls)
    rw [normE_ok env atoms ls hA a x hx, normE_ok env atoms ls hA b y hy]
    exact (sameRel_ok env op r.1 x y _ _ h).symm
  | .and p q, g, h => by
    obtain ⟨⟨g1, g2⟩, hg, h⟩ := optAll_true h
    have h := (Bool.and_eq_true _ _).mp h
    rw [andParts_eval env hg, tie_ok atoms ls bs bfs hA hB p g1 h.1, tie_ok atoms ls bs bfs hA hB q g2 h.2]
    exact Iff.rfl
  | .or p q, g, h => by
    obtain ⟨⟨g1, g2⟩, hg, h⟩ := optAll_true h
    have h := (Bool.and_eq_true _ _).mp h
    rw [orParts_eval env hg, tie_ok atoms ls bs bfs hA hB p g1 h.1, tie_ok atoms ls bs bfs hA hB q g2 h.2]
    exact Iff.rfl
  | .not p, g, h => by
    obtain ⟨g', hg, h⟩ := optAll_true h
    rw [notParts_eval env hg, tie_ok atoms ls bs bfs hA hB p g' h]
    exact Iff.rfl

end Tie

/-- P of the leaves' values, from the certificate of the prover's goal g and
the tie of P to g. -/
theorem tied (env : List Int) (atoms : List Atom) (hs : List F) (facts : List Fact)
    (g : F) (c : Cert) (ls : List Lin) (bs : List Bool) (bfs : List F) (p : PF)
    (hc : (checkRoot atoms hs facts g c && tie atoms ls bfs p g) = true)
    (hA : AtomsOk env atoms) (hL : LensOk env facts) (hH : AllEval env hs) (hB : BoolsOk env bs bfs) :
    p.eval env ls bs :=
  have hc := (Bool.and_eq_true _ _).mp hc
  (tie_ok env atoms ls bs bfs hA hB p g hc.2).1 (sound env atoms hs facts g c hc.1 hA hL hH)

end HonkCert

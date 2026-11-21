import Lean
/-! Negative fixtures for honkc's kernel (honkc/kernel/README.md): each
declaration below is tampered. `bad` first asks Lean's own kernel, which
must reject it (its message is logged), and then adds it unchecked
(`debug.skipKernelTC`), so lean4export writes exactly the declaration
Lean rejected; honkc's kernel must reject it too. -/
open Lean Elab Command Meta
open Lean.Elab.Term (elabTerm synthesizeSyntheticMVarsNoPostponing)

namespace KFix.Neg

def qf : Quot (fun (a b : Nat) => a % 2 = b % 2) → Nat := Quot.lift (· % 2) (fun _ _ h => h)

def bad (decl : Declaration) : CommandElabM Unit := liftCoreM do
  let env ← getEnv
  match Lean.Kernel.Environment.addDecl env.toKernelEnv {} decl with
  | .ok _ => throwError "Lean's kernel ACCEPTED a tampered declaration"
  | .error e => logInfo m!"{decl.getNames}: Lean rejects: {e.toMessageData {}}"
  -- Lean checks an inductive declaration even unchecked: those are
  -- written by ../gen_neg.py instead, from the same declaration.
  unless decl matches .inductDecl .. do
    withOptions (fun o => debug.skipKernelTC.set o true) (addDecl decl)

def term (stx : Syntax) : CommandElabM Expr := liftTermElabM do
  let e ← elabTerm stx none
  synthesizeSyntheticMVarsNoPostponing
  instantiateMVars e

def thm (n : Name) (ty val : Expr) (lps : List Name := []) : Declaration :=
  .thmDecl { name := n, levelParams := lps, type := ty, value := val }

def dfn (n : Name) (ty val : Expr) (lps : List Name := []) : Declaration :=
  .defnDecl { name := n, levelParams := lps, type := ty, value := val, hints := .abbrev, safety := .safe }

-- A proof of 2 + 2 = 4 given for 2 + 2 = 5.
run_cmd do bad (thm `KFix.Neg.wrongProof (← term (← `(2 + 2 = 5))) (← term (← `((rfl : 2 + 2 = 4)))))
-- A string given for a Nat.
run_cmd do bad (dfn `KFix.Neg.defType (mkConst ``Nat) (mkStrLit "x"))
-- A theorem whose type is not a proposition.
run_cmd do bad (thm `KFix.Neg.notProp (mkConst ``Nat) (mkNatLit 0))
-- An undeclared universe parameter.
run_cmd do bad (dfn `KFix.Neg.undefUniv (mkSort (mkLevelSucc (mkLevelParam `v))) (mkSort (mkLevelParam `v)) [`u])
-- A duplicated universe parameter.
run_cmd do bad (dfn `KFix.Neg.dupUniv (mkSort Level.one) (mkConst ``Nat) [`u, `u])
-- The wrong number of universe levels.
run_cmd do bad (dfn `KFix.Neg.levelCount (mkSort Level.one) (mkApp (mkConst ``List []) (mkConst ``Nat)))
-- A loose bound variable.
run_cmd do bad (dfn `KFix.Neg.looseBVar (mkConst ``Nat) (mkBVar 0))
-- A projection out of a non-structure.
run_cmd do bad (dfn `KFix.Neg.badProj (mkConst ``Nat) (mkProj ``Prod 0 (mkNatLit 0)))
-- Big naturals that do not multiply to the claim.
run_cmd do bad (thm `KFix.Neg.natLit (← term (← `(100000000000000000000 * 3 = 300000000000000000001))) (← term (← `((rfl : 300000000000000000001 = 300000000000000000001)))))
-- String literals that differ.
run_cmd do bad (thm `KFix.Neg.strLit (← term (← `("ab" = "ba"))) (← term (← `((rfl : "ab" = "ab")))))
-- A quotient lift that does not reduce to the claim.
run_cmd do bad (thm `KFix.Neg.quotLift (← term (← `(KFix.Neg.qf (Quot.mk _ 5) = 0))) (← term (← `((rfl : 0 = 0)))))
-- Large elimination out of Or (a Prop that only eliminates into Prop).
run_cmd do
  let h ← term (← `((Or.inl trivial : True ∨ False)))
  let motive := mkLambda `x .default (← term (← `(True ∨ False))) (mkConst ``Nat)
  let v := mkAppN (mkConst ``Or.casesOn) #[mkConst ``True, mkConst ``False, motive, h,
    mkLambda `a .default (mkConst ``True) (mkNatLit 0), mkLambda `a .default (mkConst ``False) (mkNatLit 1)]
  bad (dfn `KFix.Neg.largeElim (mkConst ``Nat) v)
-- A non-positive occurrence in a constructor.
run_cmd do
  let t := mkConst `KFix.Neg.NonPos
  bad (.inductDecl [] 0 [.mk `KFix.Neg.NonPos (mkSort Level.one)
    [.mk `KFix.Neg.NonPos.mk (mkForall `f .default (mkForall `x .default t (mkConst ``Nat)) t)]] false)
-- A field in a universe too big for its type.
run_cmd do
  let t := mkConst `KFix.Neg.Small
  bad (.inductDecl [] 0 [.mk `KFix.Neg.Small (mkSort Level.one)
    [.mk `KFix.Neg.Small.mk (mkForall `x .default (mkSort Level.one) t)]] false)
-- A constructor returning the type at other parameters.
run_cmd do
  let t := mkConst `KFix.Neg.NonUniform
  bad (.inductDecl [] 1 [.mk `KFix.Neg.NonUniform (mkForall `α .default (mkSort Level.one) (mkSort Level.one))
    [.mk `KFix.Neg.NonUniform.mk (mkForall `α .default (mkSort Level.one) (mkApp t (mkConst ``Nat)))]] false)

-- A constructor named as the type's recursor will be.
run_cmd do
  let t := mkConst `KFix.Neg.Shadow
  bad (.inductDecl [] 0 [.mk `KFix.Neg.Shadow (mkSort Level.one)
    [.mk `KFix.Neg.Shadow.rec t, .mk `KFix.Neg.Shadow.mk t]] false)

end KFix.Neg

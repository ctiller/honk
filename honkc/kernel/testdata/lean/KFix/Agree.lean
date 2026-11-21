import KFix.Neg
/-! The Lean pipeline's artifact for the acceptance case
tests/proofs/ordinary_return_ok.honk, written by hand as `honkic` would
write it until it translates programs (honkc/kernel/README.md, agreement
harness): the program's function `f` is the constant `Honk.fn.f`, an `i64`
an `Int`, and an obligation of `proof p` the theorem `Honk.ob.p`. -/
open Lean Elab Command

namespace Honk.fn
-- fn conditional(n: i64) -> i64 { if n > 0 { return 7; } 0 }
def conditional (n : Int) : Int := if n > 0 then 7 else 0
end Honk.fn

namespace Honk.ob
-- verified(proven) proof values() conditional(1) == 7 && conditional(0) == 0
theorem values : Honk.fn.conditional 1 = 7 ∧ Honk.fn.conditional 0 = 0 := ⟨rfl, rfl⟩
end Honk.ob

-- A false obligation about the same function: both pipelines must reject it.
run_cmd do KFix.Neg.bad (KFix.Neg.thm `Honk.ob.wrong (← KFix.Neg.term (← `(Honk.fn.conditional 1 = 8)))
  (← KFix.Neg.term (← `(Honk.ob.values.1))))

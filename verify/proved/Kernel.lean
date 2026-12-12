import Lean
/-!
Proof by running: `kernel_rfl` closes `a = b` with `Eq.refl a`, and leaves
the check that `b` is `a` to Lean's kernel, which decides it by running both
sides. Where a function's inputs are partly known (the bytes of one
instruction) and partly not (what the registers hold), the kernel runs the
function on the known part and carries the unknown part along, so one such
proof speaks for every value of the unknowns.

`fin16` splits a claim about every register number into its sixteen cases.
-/
open Lean Elab Tactic Meta

elab "kernel_rfl" : tactic => do
  let g ← getMainGoal
  let t ← whnfR (← instantiateMVars (← g.getType))
  let some (_, a, _) := t.eq? | throwError "kernel_rfl: the goal is not an equation"
  g.assign (← mkEqRefl a)

theorem fin16 {P : Fin 16 → Prop} (h0 : P 0) (h1 : P 1) (h2 : P 2) (h3 : P 3) (h4 : P 4) (h5 : P 5) (h6 : P 6)
    (h7 : P 7) (h8 : P 8) (h9 : P 9) (h10 : P 10) (h11 : P 11) (h12 : P 12) (h13 : P 13) (h14 : P 14)
    (h15 : P 15) : ∀ i, P i
  | ⟨0, _⟩ => h0 | ⟨1, _⟩ => h1 | ⟨2, _⟩ => h2 | ⟨3, _⟩ => h3 | ⟨4, _⟩ => h4 | ⟨5, _⟩ => h5 | ⟨6, _⟩ => h6
  | ⟨7, _⟩ => h7 | ⟨8, _⟩ => h8 | ⟨9, _⟩ => h9 | ⟨10, _⟩ => h10 | ⟨11, _⟩ => h11 | ⟨12, _⟩ => h12
  | ⟨13, _⟩ => h13 | ⟨14, _⟩ => h14 | ⟨15, _⟩ => h15
  | ⟨n + 16, h⟩ => absurd h (by omega)

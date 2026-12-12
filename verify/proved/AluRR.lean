import Honk
import Kernel
import X64m
import X64enc
import Step
import MovRR
/-!
Arithmetic between registers: what `honkc`'s encoder writes for `add`,
`sub` and `cmp` of two registers (`x64::alu_rr`,
honkc/be/x64/x64_enc.honk), run by the machine model, computes the result
and the flags as `x64m`'s own `eval_add` and `eval_sub` do, writes the
destination (not for `cmp`), and passes the instruction (`alu_rr_steps`).

The claim is for each of those three operations, every integer width,
every pair of registers, and every machine that takes a step, has the
bytes at its `rip`, and does not record its draws (the fuzz harness's
bookkeeping, which the flag writes would otherwise consult). The flags
are stated in the model's words, not yet as a specification of their own.
`and`, `or` and `xor` leave AF undefined, which the model draws from its
tape: they are not proved here.
-/
namespace Proofs
open Honk

/-- `x64::alu_rr` on an empty buffer: `d := d op s` at width `t`. -/
def aluRR (op : x64.Alu) (t : x64.Ty) (d s : Fin 16) : M x64.Code := x64.alu_rr {} op t (gpr d) (gpr s)

/-- The operations proved here. -/
def aluOp (op : x64.Alu) : Prop := op = .Add ∨ op = .Sub ∨ op = .Cmp

/-- A machine that does not record its draws. -/
def quiet (m : x64m.Machine) : x64m.Machine := { m with record_draws := false }

theorem quiet_eq (m : x64m.Machine) (h : m.record_draws = false) : quiet m = m := by
  cases m
  simp_all [quiet]

/-- The operation on register `d` with register `s`, in the model's words: its operands at width
`t`, the result and flags by `x64m`'s own functions, the destination written (not for `cmp`), `rip`
past the instruction. -/
def aluSem (op : x64.Alu) (t : x64.Ty) (d s : Fin 16) (len : Nat) (m : x64m.Machine) : M x64m.Machine := do
  let a ← x64m.get_reg m (I.lit 64 d.val) (sizeOf t) true
  let b ← x64m.get_reg m (I.lit 64 s.val) (sizeOf t) true
  let next := U.add m.rip (U.lit 64 len)
  match op with
  | .Add => do
    let (res, m1) ← x64m.eval_add m (sizeOf t) a b false
    let m2 ← x64m.set_reg m1 (I.lit 64 d.val) (sizeOf t) true res
    pure { m2 with rip := next }
  | .Sub => do
    let (res, m1) ← x64m.eval_sub m (sizeOf t) a b false
    let m2 ← x64m.set_reg m1 (I.lit 64 d.val) (sizeOf t) true res
    pure { m2 with rip := next }
  | .Cmp => do
    let (_, m1) ← x64m.eval_sub m (sizeOf t) a b false
    pure { m1 with rip := next }
  | _ => throw Abort.unreachable

set_option maxRecDepth 100000 in
set_option maxHeartbeats 4000000 in
theorem add_rr_runs (t : x64.Ty) (ht : gprWidth t) :
    ∀ (d s : Fin 16) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    succeeds (aluRR .Add t d s) = true ∧
    decodes (fetchOf base (bytesOf (aluRR .Add t d s)) tl otl h ho) = true ∧
    x64m.exec_insn (quiet m) (decoded (fetchOf base (bytesOf (aluRR .Add t d s)) tl otl h ho)) =
      aluSem .Add t d s (bytesOf (aluRR .Add t d s)).length (quiet m) := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro m base tl otl h ho; refine ⟨?_, ?_, ?_⟩ <;> kernel_rfl)

set_option maxRecDepth 100000 in
set_option maxHeartbeats 4000000 in
theorem sub_rr_runs (t : x64.Ty) (ht : gprWidth t) :
    ∀ (d s : Fin 16) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    succeeds (aluRR .Sub t d s) = true ∧
    decodes (fetchOf base (bytesOf (aluRR .Sub t d s)) tl otl h ho) = true ∧
    x64m.exec_insn (quiet m) (decoded (fetchOf base (bytesOf (aluRR .Sub t d s)) tl otl h ho)) =
      aluSem .Sub t d s (bytesOf (aluRR .Sub t d s)).length (quiet m) := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro m base tl otl h ho; refine ⟨?_, ?_, ?_⟩ <;> kernel_rfl)

set_option maxRecDepth 100000 in
set_option maxHeartbeats 4000000 in
theorem cmp_rr_runs (t : x64.Ty) (ht : gprWidth t) :
    ∀ (d s : Fin 16) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    succeeds (aluRR .Cmp t d s) = true ∧
    decodes (fetchOf base (bytesOf (aluRR .Cmp t d s)) tl otl h ho) = true ∧
    x64m.exec_insn (quiet m) (decoded (fetchOf base (bytesOf (aluRR .Cmp t d s)) tl otl h ho)) =
      aluSem .Cmp t d s (bytesOf (aluRR .Cmp t d s)).length (quiet m) := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro m base tl otl h ho; refine ⟨?_, ?_, ?_⟩ <;> kernel_rfl)

/-- By running: the operation is encoded; its bytes, at the head of any window, decode; and what
they decode to, executed on any quiet machine, is `aluSem`. -/
theorem alu_rr_runs (t : x64.Ty) (ht : gprWidth t) (op : x64.Alu) (hop : aluOp op) :
    ∀ (d s : Fin 16) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    succeeds (aluRR op t d s) = true ∧
    decodes (fetchOf base (bytesOf (aluRR op t d s)) tl otl h ho) = true ∧
    x64m.exec_insn (quiet m) (decoded (fetchOf base (bytesOf (aluRR op t d s)) tl otl h ho)) =
      aluSem op t d s (bytesOf (aluRR op t d s)).length (quiet m) := by
  rcases hop with rfl | rfl | rfl
  · exact add_rr_runs t ht
  · exact sub_rr_runs t ht
  · exact cmp_rr_runs t ht

/-- For each of `add`, `sub` and `cmp`, every width `t` of a general register,
registers `d` and `s`, and machine `m` that takes a step, does not record its draws, and has at its
`rip` the bytes `x64::alu_rr` writes: one `x64m::step` is `aluSem`, one unit of fuel spent. -/
theorem alu_rr_steps (t : x64.Ty) (ht : gprWidth t) (op : x64.Alu) (hop : aluOp op) (d s : Fin 16)
    (m : x64m.Machine) (hs : Steps m) (hq : m.record_draws = false)
    (hc : CodeAt m (bytesOf (aluRR op t d s))) :
    succeeds (aluRR op t d s) = true ∧
    x64m.step m = aluSem op t d s (bytesOf (aluRR op t d s)).length (spent m) := by
  obtain ⟨tl, otl, h, ho, hw⟩ := hc
  obtain ⟨he, hd, hx⟩ := alu_rr_runs t ht op hop d s (spent m) m.rip tl otl h ho
  have e : quiet (spent m) = spent m := quiet_eq (spent m) hq
  rw [e] at hx
  exact ⟨he, (step_decoded m _ hs hw hd).trans hx⟩

end Proofs

#print axioms Proofs.alu_rr_steps

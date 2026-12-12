import Honk
import Kernel
import X64m
import X64enc
/-!
The first instruction: what `honkc`'s encoder writes for a register move
(`x64::mov_rr`, honkc/be/x64/x64_enc.honk), run by the machine model
(`x64m::step`, machine/x64/exec.honk), moves the register and changes
nothing else.

Both functions are the ones honkic reads from the Honk source; nothing of
them is restated here. The claim is for every integer width, every pair of
registers, and every machine state: only the code is fixed (the
instruction's bytes, alone, at `CODE_BASE`).
-/
namespace Proofs
open Honk

/-- The bytes an encoder wrote into an empty buffer, or none where it ended in a Check. -/
def bytesOf (e : M x64.Code) : Array (U 8) :=
  match e with
  | .ok c => c.bytes
  | .error _ => #[]

def succeeds (e : M α) : Bool :=
  match e with
  | .ok _ => true
  | .error _ => false

/-- A machine about to run `code`, which alone is mapped; everything else is as in `s`. -/
def onlyCode (code : Array (U 8)) (s : x64m.Machine) : x64m.Machine :=
  { s with
    rip := x64m.CODE_BASE, halt := x64m.Halt.Running, fuel := I.lit 64 1, stop_rip := x64m.HALT_RIP,
    extern_lo := U.lit 64 0, extern_hi := U.lit 64 0,
    regions := #[{ base := x64m.CODE_BASE, len := U.lit 64 code.size, perm := x64m.PERM_RX, data_off := I.lit 64 0 }],
    mem := code, written := Array.replicate code.size true }

def gpr (i : Fin 16) : x64.Gpr := { n := I.lit 64 i.val }

/-- What a move of width `t` leaves in a register that held `old`, from one that holds `src`: a
64-bit move copies; a 32-bit move copies the low half and clears the high; 16- and 8-bit moves
replace the low bits and keep the rest. -/
def movSpec (t : x64.Ty) (old src : U 64) : U 64 :=
  ⟨match t with
    | .I8 => (old.bv &&& 0xffffffffffffff00#64) ||| (src.bv &&& 0xff#64)
    | .I16 => (old.bv &&& 0xffffffffffff0000#64) ||| (src.bv &&& 0xffff#64)
    | .I32 => src.bv &&& 0xffffffff#64
    | _ => src.bv⟩

/-- The same, in the words `machine/x64` computes it in. -/
def movModel : x64.Ty → U 64 → U 64 → U 64
  | .I8, old, src => U.or (U.and old (U.lit 64 0xffffffffffffff00)) (U.and (U.and src (U.lit 64 0xff)) (U.lit 64 0xff))
  | .I16, old, src => U.or (U.and old (U.lit 64 0xffffffffffff0000)) (U.and (U.and src (U.lit 64 0xffff)) (U.lit 64 0xffff))
  | .I32, _, src => U.and (U.and src (U.lit 64 0xffffffff)) (U.lit 64 0xffffffff)
  | _, _, src => src

theorem movModel_eq (t : x64.Ty) (old src : U 64) : movModel t old src = movSpec t old src := by
  cases t <;> simp [movModel, movSpec, U.or, U.and, U.lit, BitVec.and_assoc]

/-- The machine after the move: the destination register holds `f old src`, the instruction is
passed, one unit of fuel is spent, and nothing else differs. -/
def moved (f : U 64 → U 64 → U 64) (d s : Fin 16) (code : Array (U 8)) (st : x64m.Machine) : x64m.Machine :=
  { onlyCode code st with
    regs := st.regs.set d (f st.regs[d] st.regs[s]),
    rip := U.lit 64 (0x100000 + code.size), fuel := I.lit 64 0 }

/-- `x64::mov_rr` on an empty buffer: register `s` to register `d` at width `t`. -/
def movRR (t : x64.Ty) (d s : Fin 16) : M x64.Code := x64.mov_rr {} t (gpr d) (gpr s)

def gprWidth (t : x64.Ty) : Prop := t = .I8 ∨ t = .I16 ∨ t = .I32 ∨ t = .I64

set_option maxRecDepth 100000 in
theorem mov_rr_runs (t : x64.Ty) (ht : gprWidth t) : ∀ (d s : Fin 16) (st : x64m.Machine),
    succeeds (movRR t d s) = true ∧
    x64m.step (onlyCode (bytesOf (movRR t d s)) st) = .ok (moved (movModel t) d s (bytesOf (movRR t d s)) st) := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro st; refine ⟨?_, ?_⟩ <;> kernel_rfl)

/-- For every width `t` of a general register, registers `d` and `s`, and machine state `st`:
`x64::mov_rr` encodes the move, and one `x64m::step` of a machine holding those bytes leaves `d`
with `movSpec t` of what `d` and `s` held, passes the instruction, and changes nothing else. -/
theorem mov_rr_moves (t : x64.Ty) (ht : gprWidth t) (d s : Fin 16) (st : x64m.Machine) :
    succeeds (movRR t d s) = true ∧
    x64m.step (onlyCode (bytesOf (movRR t d s)) st) = .ok (moved (movSpec t) d s (bytesOf (movRR t d s)) st) := by
  have h := mov_rr_runs t ht d s st
  have e : movModel t = movSpec t := funext fun old => funext fun src => movModel_eq t old src
  rw [e] at h
  exact h

end Proofs

#print axioms Proofs.mov_rr_moves

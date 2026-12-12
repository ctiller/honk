import Honk
import Kernel
import X64m
import X64enc
import Step
/-!
The first instruction: what `honkc`'s encoder writes for a register move
(`x64::mov_rr`, honkc/be/x64/x64_enc.honk), run by the machine model
(`x64m::step`, machine/x64/exec.honk), moves the register and changes
nothing else.

Both functions are the ones honkic reads from the Honk source; nothing of
them is restated here. The claim is for every integer width, every pair of
registers, and every machine that takes a step and has the instruction's
bytes at its `rip` (`mov_rr_moves`); a machine that holds those bytes alone
is one (`mov_rr_alone`), so the claim's conditions can be met.
-/
namespace Proofs
open Honk

/-- The bytes an encoder wrote into an empty buffer, or none where it ended in a Check. -/
def bytesOf (e : M x64.Code) : List (U 8) :=
  match e with
  | .ok c => c.bytes.toList
  | .error _ => []

def succeeds (e : M α) : Bool :=
  match e with
  | .ok _ => true
  | .error _ => false

def gpr (i : Fin 16) : x64.Gpr := { n := I.lit 64 i.val }

/-- `x64::mov_rr` on an empty buffer: register `s` to register `d` at width `t`. -/
def movRR (t : x64.Ty) (d s : Fin 16) : M x64.Code := x64.mov_rr {} t (gpr d) (gpr s)

/-- The widths of a general register. -/
def gprWidth (t : x64.Ty) : Prop := t = .I8 ∨ t = .I16 ∨ t = .I32 ∨ t = .I64

/-- The size in bytes of a width, as `machine/x64` counts it. -/
def sizeOf : x64.Ty → I 64
  | .I8 => I.lit 64 1
  | .I16 => I.lit 64 2
  | .I32 => I.lit 64 4
  | _ => I.lit 64 8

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

/-- The machine `m` after a move of `len` bytes: register `d` holds `f` of what `d` and `s` held,
`rip` is past the instruction, and nothing else differs. -/
def moved (f : U 64 → U 64 → U 64) (d s : Fin 16) (len : Nat) (m : x64m.Machine) : x64m.Machine :=
  { m with regs := m.regs.set d (f m.regs[d] m.regs[s]), rip := U.add m.rip (U.lit 64 len) }

/-- By running: the move is encoded; its bytes, at the head of any window, decode; and what they
decode to, executed on any machine, moves the register. -/
theorem mov_rr_runs (t : x64.Ty) (ht : gprWidth t) :
    ∀ (d s : Fin 16) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    succeeds (movRR t d s) = true ∧
    decodes (fetchOf base (bytesOf (movRR t d s)) tl otl h ho) = true ∧
    x64m.exec_insn m (decoded (fetchOf base (bytesOf (movRR t d s)) tl otl h ho)) =
      .ok (moved (movModel t) d s (bytesOf (movRR t d s)).length m) := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro m base tl otl h ho; refine ⟨?_, ?_, ?_⟩ <;> kernel_rfl)

/-- For every width `t` of a general register, registers `d` and `s`, and machine `m` that takes
a step and has at its `rip` the bytes `x64::mov_rr` writes for the move: one `x64m::step` leaves
`d` with `movSpec t` of what `d` and `s` held, passes the instruction, spends one unit of fuel,
and changes nothing else. -/
theorem mov_rr_moves (t : x64.Ty) (ht : gprWidth t) (d s : Fin 16) (m : x64m.Machine) (hs : Steps m)
    (hc : CodeAt m (bytesOf (movRR t d s))) :
    succeeds (movRR t d s) = true ∧
    x64m.step m = .ok (moved (movSpec t) d s (bytesOf (movRR t d s)).length (spent m)) := by
  obtain ⟨tl, otl, h, ho, hw⟩ := hc
  obtain ⟨he, hd, hx⟩ := mov_rr_runs t ht d s (spent m) m.rip tl otl h ho
  have e : movModel t = movSpec t := funext fun old => funext fun src => movModel_eq t old src
  rw [e] at hx
  exact ⟨he, (step_decoded m _ hs hw hd).trans hx⟩

/-- A machine about to run `code`, which alone is mapped; everything else is as in `st`. -/
def onlyCode (code : List (U 8)) (st : x64m.Machine) : x64m.Machine :=
  { st with
    rip := x64m.CODE_BASE, halt := x64m.Halt.Running, fuel := I.lit 64 1, stop_rip := x64m.HALT_RIP,
    extern_lo := U.lit 64 0, extern_hi := U.lit 64 0,
    regions := #[{ base := x64m.CODE_BASE, len := U.lit 64 code.length, perm := x64m.PERM_RX, data_off := I.lit 64 0 }],
    mem := ⟨code⟩, written := Array.replicate code.length true }

/-- The conditions of `mov_rr_moves` can be met: a machine holding the move alone takes a step and
has the move's bytes at its `rip`. -/
theorem mov_rr_alone (t : x64.Ty) (ht : gprWidth t) : ∀ (d s : Fin 16) (st : x64m.Machine),
    Steps (onlyCode (bytesOf (movRR t d s)) st) ∧ CodeAt (onlyCode (bytesOf (movRR t d s)) st) (bytesOf (movRR t d s)) := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro st; refine ⟨⟨?_, ?_, ?_, ?_⟩, codeAt_padded _ _ ?_ ?_ ?_⟩ <;> kernel_rfl)

end Proofs

#print axioms Proofs.mov_rr_moves
#print axioms Proofs.mov_rr_alone

import Honk
import Kernel
import X64m
import X64enc
import Step
import MovRR
/-!
A store through a base register: what `honkc`'s encoder writes for
`mov [b + disp], r` (`x64::mov_mr` with `Mem.Base`,
honkc/be/x64/x64_enc.honk), run by the machine model, writes the register
to memory through `x64m::write_mem` and passes the instruction
(`mov_mr_stores8`).

The claim is for every integer width, every pair of registers, every
displacement that is not zero and fits a byte, and every machine that
takes a step and has the bytes at its `rip`. Displacements of zero and of
four bytes, and the load `mov_rm`, are not proved yet.

The displacement is not known, so three things differ from `MovRR.lean`:
the encoder's tests of it are rewritten from the hypotheses before the
kernel runs the rest (`mov_mr_bytes8`); the window holds an unknown byte,
which the kernel carries through the decoder (`mov_mr_runs8`); and a lemma
about bit vectors says the decoder makes the displacement of its low byte
(`disp8_low8`). What `x64m::write_mem` does to a machine's memory is not
unfolded here.
-/
namespace Proofs
open Honk

/-- What a computation that ends in no Check gives. -/
def val [Inhabited α] (e : M α) : α :=
  match e with
  | .ok v => v
  | .error _ => default

/-- `x64::mov_mr` on an empty buffer: register `r`, at width `t`, to the memory at register `b` plus `disp`. -/
def movMR (t : x64.Ty) (b r : Fin 16) (disp : I 64) : M x64.Code :=
  x64.mov_mr {} t (x64.Mem.Base (gpr b) disp) (gpr r)

/-- The low byte of a displacement, as `x64::put8` writes it. -/
def low8 (disp : I 64) : U 8 := I.wrapU 8 (I.and disp (I.lit 64 255))

/-- The displacement the decoder makes of one byte, in the model's words. -/
def disp8Of (x : U 8) : I 64 := U.wrapI 64 (val (x64m.sext_val (U.widen 64 x) (I.lit 64 1)))

/-- The bytes of a store with a one-byte displacement: those of the same store with displacement 1,
the last replaced. -/
def store8 (t : x64.Ty) (b r : Fin 16) (x : U 8) : List (U 8) := (bytesOf (movMR t b r (I.lit 64 1))).dropLast ++ [x]

/-- The size in bytes of a width, as `machine/x64` counts it. -/
def sizeOf : x64.Ty → I 64
  | .I8 => I.lit 64 1
  | .I16 => I.lit 64 2
  | .I32 => I.lit 64 4
  | _ => I.lit 64 8

/-- A store of register `r` to the memory at `a`, in the model's words. -/
def stored (t : x64.Ty) (r : Fin 16) (a : x64m.Addr) (len : Nat) (m : x64m.Machine) : M x64m.Machine := do
  let v ← x64m.get_reg m (I.lit 64 r.val) (sizeOf t) true
  let (ok, m1) ← x64m.write_rm m a (sizeOf t) true (U.add m.rip (U.lit 64 len)) v
  if !ok then pure m1 else pure { m1 with rip := U.add m.rip (U.lit 64 len) }

/-- With a displacement that is not zero and fits a byte, `x64::mov_mr` writes `store8`. -/
theorem mov_mr_bytes8 (t : x64.Ty) (ht : gprWidth t) : ∀ (b r : Fin 16) (disp : I 64),
    x64.fits8 disp = .ok true → x64.fits_i32 disp = .ok true → (disp == I.lit 64 0) = false →
    movMR t b r disp = .ok { bytes := ⟨store8 t b r (low8 disp)⟩ } := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  (intro b r disp h8 h32 hz
   simp only [movMR, x64.mov_mr, x64.enc_rm, x64.amode, x64.mem_ok, x64.disp_mode, h8, h32, hz]
   revert b r
   refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
   refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
   kernel_rfl)

/-- By running: `store8` with any last byte decodes, and what it decodes to, executed on any
machine, is the store. -/
theorem mov_mr_runs8 (t : x64.Ty) (ht : gprWidth t) :
    ∀ (b r : Fin 16) (x : U 8) (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    decodes (fetchOf base (store8 t b r x) tl otl h ho) = true ∧
    x64m.exec_insn m (decoded (fetchOf base (store8 t b r x) tl otl h ho)) =
      stored t r { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := disp8Of x }
        (store8 t b r x).length m := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x m base tl otl h ho; refine ⟨?_, ?_⟩ <;> kernel_rfl)

/-- The model's sign extension of a byte is sign extension, for each of the 256 bytes. -/
theorem disp8Of_all : ∀ n : Fin (2 ^ 8), disp8Of ⟨(BitVec.ofFin n : BitVec 8)⟩ = ⟨(BitVec.ofFin n : BitVec 8).signExtend 64⟩ := by
  decide +kernel

theorem disp8Of_eq (x : U 8) : disp8Of x = ⟨x.bv.signExtend 64⟩ := disp8Of_all x.bv.toFin

theorem trunc_and (d : BitVec 64) : (d &&& 255#64).setWidth 8 = d.setWidth 8 := by
  apply BitVec.eq_of_toNat_eq
  simp only [BitVec.toNat_setWidth, BitVec.toNat_and]
  have : (255#64 : BitVec 64).toNat = 2 ^ 8 - 1 := by decide
  rw [this, Nat.and_two_pow_sub_one_eq_mod]
  omega

theorem low8_bits (d : BitVec 64) (h1 : (-128#64).sle d = true) (h2 : d.sle 127#64 = true) :
    ((d &&& 255#64).signExtend 8).signExtend 64 = d := by
  have e : (d &&& 255#64).signExtend 8 = d.setWidth 8 := by
    rw [BitVec.signExtend_eq_setWidth_of_le _ (by decide), trunc_and]
  rw [e]
  apply BitVec.eq_of_toInt_eq
  rw [BitVec.toInt_signExtend_of_le (by decide)]
  simp only [BitVec.sle, decide_eq_true_eq] at h1 h2
  have a1 : (-128#64 : BitVec 64).toInt = -128 := by decide
  have a2 : (127#64 : BitVec 64).toInt = 127 := by decide
  rw [a1] at h1; rw [a2] at h2
  have c1 := BitVec.toInt_eq_toNat_cond d
  have c2 := BitVec.toInt_eq_toNat_cond (d.setWidth 8)
  have hn : (d.setWidth 8).toNat = d.toNat % 256 := by simp [BitVec.toNat_setWidth]
  have hl := d.isLt
  rw [hn] at c2
  rw [c2, c1]
  rw [c1] at h1 h2
  by_cases p : 2 * d.toNat < 2 ^ 64 <;> by_cases q : 2 * (d.toNat % 256) < 2 ^ 8 <;>
    simp only [p, q, if_true, if_false] at h1 h2 ⊢ <;> omega

/-- A displacement that fits a byte is what the decoder makes of its low byte. -/
theorem disp8_low8 (disp : I 64) (h8 : x64.fits8 disp = .ok true) : disp8Of (low8 disp) = disp := by
  rw [disp8Of_eq]
  have h : (I.le (I.lit 64 (-128)) disp && I.le disp (I.lit 64 127)) = true := by
    have := h8
    simp only [x64.fits8] at this
    exact Except.ok.inj this
  simp only [Bool.and_eq_true, I.le] at h
  have e := low8_bits disp.bv h.1 h.2
  cases disp with
  | mk d => exact congrArg I.mk e

/-- What `x64m::get_reg` gives of a register at a width (with a REX prefix, or outside spl..dil). -/
def lowBits : x64.Ty → U 64 → U 64
  | .I8, x => U.and x (U.lit 64 0xff)
  | .I16, x => U.and x (U.lit 64 0xffff)
  | .I32, x => U.and x (U.lit 64 0xffffffff)
  | _, x => x

/-- The store: the low `t` bits of register `r` written by `x64m::write_mem` at register `b` plus
`disp`; where the write succeeds, `rip` passes the instruction; nothing else differs. -/
def storeMem (t : x64.Ty) (b r : Fin 16) (disp : I 64) (len : Nat) (m : x64m.Machine) : M x64m.Machine := do
  let (ok, m1) ← x64m.write_mem m (U.add (I.wrapU 64 disp) m.regs[b]) (sizeOf t) (lowBits t m.regs[r])
  if !ok then pure m1 else pure { m1 with rip := U.add m.rip (U.lit 64 len) }

theorem get_reg_low (t : x64.Ty) (ht : gprWidth t) : ∀ (r : Fin 16) (m : x64m.Machine),
    x64m.get_reg m (I.lit 64 r.val) (sizeOf t) true = .ok (lowBits t m.regs[r]) := by
  rcases ht with rfl | rfl | rfl | rfl <;>
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;> (intro m; kernel_rfl)

theorem base_addr : ∀ (b : Fin 16) (d : I 64) (m : x64m.Machine) (next : U 64),
    x64m.effective_addr m { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := d } next =
      .ok (U.add (I.wrapU 64 d) m.regs[b]) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;> (intro d m next; kernel_rfl)

theorem write_rm_mem (m : x64m.Machine) (a : x64m.Addr) (h : a.is_mem = true) (size : I 64) (rex : Bool)
    (next v : U 64) :
    x64m.write_rm m a size rex next v = (do
      let addr ← x64m.effective_addr m a next
      x64m.write_mem m addr size v) := by
  unfold x64m.write_rm
  simp [h]

theorem stored_store (t : x64.Ty) (ht : gprWidth t) (b r : Fin 16) (d : I 64) (len : Nat) (m : x64m.Machine) :
    stored t r { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := d } len m =
      storeMem t b r d len m := by
  unfold stored storeMem
  rw [get_reg_low t ht r m]
  simp only [ok_bind]
  rw [write_rm_mem m { is_mem := true, has_base := true, base := I.lit 64 b.val, disp := d } rfl, base_addr b d m]
  simp only [ok_bind]

/-- For every width `t` of a general register, registers `b` and `r`, displacement `disp` that
is not zero and fits a byte, and machine `m` that takes a step and has at its `rip` the bytes
`x64::mov_mr` writes for the store: one `x64m::step` is `storeMem`: the low `t` bits of `r`
written by `x64m::write_mem` at `b` plus `disp`, `rip` past the instruction where the write
succeeds, one unit of fuel spent, and nothing else. -/
theorem mov_mr_stores8 (t : x64.Ty) (ht : gprWidth t) (b r : Fin 16) (disp : I 64)
    (h8 : x64.fits8 disp = .ok true) (h32 : x64.fits_i32 disp = .ok true) (hz : (disp == I.lit 64 0) = false)
    (m : x64m.Machine) (hs : Steps m) (hc : CodeAt m (bytesOf (movMR t b r disp))) :
    succeeds (movMR t b r disp) = true ∧
    x64m.step m = storeMem t b r disp (bytesOf (movMR t b r disp)).length (spent m) := by
  have hb := mov_mr_bytes8 t ht b r disp h8 h32 hz
  have hbytes : bytesOf (movMR t b r disp) = store8 t b r (low8 disp) := by rw [hb]; rfl
  refine ⟨by rw [hb]; rfl, ?_⟩
  rw [hbytes] at hc ⊢
  obtain ⟨tl, otl, h, ho, hw⟩ := hc
  obtain ⟨hd, hx⟩ := mov_mr_runs8 t ht b r (low8 disp) (spent m) m.rip tl otl h ho
  rw [step_decoded m _ hs hw hd, hx, disp8_low8 disp h8, stored_store t ht]

end Proofs

#print axioms Proofs.mov_mr_stores8

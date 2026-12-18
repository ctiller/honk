import Honk
import Kernel
import X64m
import X64enc
import Step
import MovRR
import Disp
/-!
A constant into a register: what `x64::mov_ri` (honkc/be/x64/x64_enc.honk)
writes, run by `x64m::step`, leaves the register holding the constant at the
move's width, and changes nothing else (`mov_ri_sets`): for every width,
register, immediate the width takes, and machine that takes a step and has
the bytes at its `rip`.

`x64::mov_ri` calls itself (a 64-bit constant that fits 32 bits unsigned is
written as the 32-bit move), so honkic's Lean of it is a recursion on the
depth left (`x64.«mov_ri'rec»`); here it is unfolded as deep as it goes, twice.
The encoder chooses among forms by the immediate; its tests are rewritten
from the hypotheses, and the kernel runs the rest. The immediate's bytes are
not known: the kernel carries them through the decoder, and lemmas about bit
vectors say what the decoder joins them to (`Disp.lean`, and below).
-/
namespace Proofs
open Honk

/-- `x64::mov_ri` on an empty buffer: the constant `v` to register `d` at width `t`. -/
def movRI (t : x64.Ty) (d : Fin 16) (v : I 64) : M x64.Code := x64.mov_ri {} t (gpr d) v

/-- The bytes of the move of `v0`, the last of them replaced by `xs`. -/
def withImm (t : x64.Ty) (d : Fin 16) (v0 : I 64) (xs : List (U 8)) : List (U 8) :=
  (bytesOf (movRI t d v0)).take ((bytesOf (movRI t d v0)).length - xs.length) ++ xs

/-- What `x64m::set_reg` leaves in a register that held `old`, given `im` at width `t`. -/
def immModel : x64.Ty → U 64 → U 64 → U 64
  | .I8, old, im => U.or (U.and old (U.lit 64 0xffffffffffffff00)) (U.and im (U.lit 64 0xff))
  | .I16, old, im => U.or (U.and old (U.lit 64 0xffffffffffff0000)) (U.and im (U.lit 64 0xffff))
  | .I32, _, im => U.and im (U.lit 64 0xffffffff)
  | _, _, im => im

/-- The machine `m` after `len` bytes that set register `d` from `im`: `d` holds `f` of what it
held and `im`, `rip` is past the instruction, and nothing else differs. -/
def immed (f : U 64 → U 64 → U 64) (d : Fin 16) (im : U 64) (m : x64m.Machine) (len : Nat) : x64m.Machine :=
  { m with regs := m.regs.set d (f m.regs[d] im), rip := U.add m.rip (U.lit 64 len) }

/-- The bytes `bs`, at the head of any window, decode, and what they decode to, executed on any
machine `m`, gives `out m bs.length`. -/
def RunsAs (bs : List (U 8)) (out : x64m.Machine → Nat → x64m.Machine) : Prop :=
  ∀ (m : x64m.Machine) (base : U 64) (tl : List (U 8)) (otl : List Bool) h ho,
    decodes (fetchOf base bs tl otl h ho) = true ∧
    x64m.exec_insn m (decoded (fetchOf base bs tl otl h ho)) = .ok (out m bs.length)

theorem step_of_runs (bs : List (U 8)) (out : x64m.Machine → Nat → x64m.Machine) (hr : RunsAs bs out)
    (m : x64m.Machine) (hs : Steps m) (hc : CodeAt m bs) : x64m.step m = .ok (out (spent m) bs.length) := by
  obtain ⟨tl, otl, h, ho, hw⟩ := hc
  obtain ⟨hd, hx⟩ := hr (spent m) m.rip tl otl h ho
  exact (step_decoded m _ hs hw hd).trans hx

/-- Two bytes as `x64m::fetch_u16` joins them. -/
def joinU2 (x0 x1 : U 8) : U 64 := U.or (U.widen 64 x0) (U.shl (U.widen 64 x1) (U.lit 64 8))

/-- Eight bytes as `x64m::fetch_u64` joins them. -/
def joinU8 (x0 x1 x2 x3 x4 x5 x6 x7 : U 8) : U 64 :=
  U.or (joinU x0 x1 x2 x3) (U.shl (joinU x4 x5 x6 x7) (U.lit 64 32))

theorem mov_ri_runs8 : ∀ (d : Fin 16) (x : U 8),
    RunsAs (withImm .I8 d (I.lit 64 1) [x]) (immed (immModel .I8) d (U.widen 64 x)) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x m base tl otl h ho; refine ⟨?_, ?_⟩ <;> kernel_rfl)

theorem mov_ri_runs16 : ∀ (d : Fin 16) (x0 x1 : U 8),
    RunsAs (withImm .I16 d (I.lit 64 1) [x0, x1]) (immed (immModel .I16) d (joinU2 x0 x1)) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x0 x1 m base tl otl h ho; refine ⟨?_, ?_⟩ <;> kernel_rfl)

theorem mov_ri_runs32 : ∀ (d : Fin 16) (x0 x1 x2 x3 : U 8),
    RunsAs (withImm .I32 d (I.lit 64 1) [x0, x1, x2, x3]) (immed (immModel .I32) d (joinU x0 x1 x2 x3)) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x0 x1 x2 x3 m base tl otl h ho; refine ⟨?_, ?_⟩ <;> kernel_rfl)

theorem mov_ri_runsS : ∀ (d : Fin 16) (x0 x1 x2 x3 : U 8),
    RunsAs (withImm .I64 d (I.lit 64 (-1)) [x0, x1, x2, x3])
      (immed (immModel .I64) d (val (x64m.sext_val (joinU x0 x1 x2 x3) (I.lit 64 4)))) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x0 x1 x2 x3 m base tl otl h ho; refine ⟨?_, ?_⟩ <;> kernel_rfl)

theorem mov_ri_runs64 : ∀ (d : Fin 16) (x0 x1 x2 x3 x4 x5 x6 x7 : U 8),
    RunsAs (withImm .I64 d (I.lit 64 1099511627776) [x0, x1, x2, x3, x4, x5, x6, x7])
      (immed (immModel .I64) d (joinU8 x0 x1 x2 x3 x4 x5 x6 x7)) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x0 x1 x2 x3 x4 x5 x6 x7 m base tl otl h ho; refine ⟨?_, ?_⟩ <;> kernel_rfl)

theorem callDepth_succ : Honk.callDepth = 65535 + 1 := by decide

/-- The tests `x64::mov_ri` makes of a 64-bit constant: it fits 32 bits unsigned; it fits 32 bits signed. -/
def small (v : I 64) : Bool := I.le (I.lit 64 0) v && I.le v (I.lit 64 4294967295)
def signed32 (v : I 64) : Bool := I.le (I.lit 64 (-2147483648)) v && I.le v (I.lit 64 2147483647)

theorem mov_ri_bytes8 : ∀ (d : Fin 16) (v : I 64), x64.imm_ok .I8 v = .ok true →
    movRI .I8 d v = .ok { bytes := ⟨withImm .I8 d (I.lit 64 1) [low8 v]⟩ } := by
  intro d v h
  unfold movRI x64.mov_ri
  rw [callDepth_succ, x64.«mov_ri'rec»]
  simp only [h]
  revert d
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;> kernel_rfl

theorem mov_ri_bytes16 : ∀ (d : Fin 16) (v : I 64), x64.imm_ok .I16 v = .ok true →
    movRI .I16 d v = .ok { bytes := ⟨withImm .I16 d (I.lit 64 1) [low8 v, low8 (I.shr v (I.lit 64 8))]⟩ } := by
  intro d v h
  unfold movRI x64.mov_ri
  rw [callDepth_succ, x64.«mov_ri'rec»]
  simp only [h]
  revert d
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;> kernel_rfl

/-- The four low bytes of `v`, as `x64::put32` writes them. -/
def bytes4 (v : I 64) : List (U 8) :=
  [low8 v, low8 (I.shr v (I.lit 64 8)), low8 (I.shr v (I.lit 64 16)), low8 (I.shr (I.shr v (I.lit 64 16)) (I.lit 64 8))]

/-! The statements below at one constant each. Over every `v` the kernel
cannot run them, and a wrong encoding fails there by recursion depth, which
does not say the statement is false; at a constant it says that. -/

theorem mov_ri_bytes32_at :
    movRI .I32 0 (I.lit 64 0x11223344) = .ok { bytes := ⟨withImm .I32 0 (I.lit 64 1) (bytes4 (I.lit 64 0x11223344))⟩ } := by
  kernel_rfl

theorem mov_ri_bytes64_at :
    movRI .I64 0 (I.lit 64 0x1122334455667788) = .ok { bytes := ⟨withImm .I64 0 (I.lit 64 1099511627776)
      (bytes4 (I.lit 64 0x1122334455667788) ++ bytes4 (I.shr (I.lit 64 0x1122334455667788) (I.lit 64 32)))⟩ } := by
  kernel_rfl

theorem mov_ri_bytes32 : ∀ (d : Fin 16) (v : I 64), x64.imm_ok .I32 v = .ok true →
    movRI .I32 d v = .ok { bytes := ⟨withImm .I32 d (I.lit 64 1) (bytes4 v)⟩ } := by
  intro d v h
  unfold movRI x64.mov_ri
  rw [callDepth_succ, x64.«mov_ri'rec»]
  simp only [h]
  revert d
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;> kernel_rfl

theorem mov_ri_bytesZ : ∀ (d : Fin 16) (v : I 64), small v = true → x64.imm_ok .I32 v = .ok true →
    movRI .I64 d v = .ok { bytes := ⟨withImm .I32 d (I.lit 64 1) (bytes4 v)⟩ } := by
  intro d v hs h
  unfold small at hs
  unfold movRI x64.mov_ri
  rw [callDepth_succ, x64.«mov_ri'rec»]
  simp only [hs]
  rw [x64.«mov_ri'rec»]
  simp only [h]
  revert d
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;> kernel_rfl

theorem mov_ri_bytesS : ∀ (d : Fin 16) (v : I 64), small v = false → signed32 v = true →
    movRI .I64 d v = .ok { bytes := ⟨withImm .I64 d (I.lit 64 (-1)) (bytes4 v)⟩ } := by
  intro d v hs hx
  unfold small at hs
  unfold signed32 at hx
  unfold movRI x64.mov_ri
  rw [callDepth_succ, x64.«mov_ri'rec»]
  simp only [hs, hx]
  revert d
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;> kernel_rfl

theorem mov_ri_bytes64 : ∀ (d : Fin 16) (v : I 64), small v = false → signed32 v = false →
    movRI .I64 d v = .ok { bytes := ⟨withImm .I64 d (I.lit 64 1099511627776)
      (bytes4 v ++ bytes4 (I.shr v (I.lit 64 32)))⟩ } := by
  intro d v hs hx
  unfold small at hs
  unfold signed32 at hx
  unfold movRI x64.mov_ri
  rw [callDepth_succ, x64.«mov_ri'rec»]
  simp only [hs, hx]
  revert d
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;> kernel_rfl

theorem pair32 (lo hi : BitVec 64) (hl : lo.toNat < 2 ^ 32) (hh : hi.toNat < 2 ^ 32) :
    (lo ||| (hi <<< 32)).toNat = lo.toNat + hi.toNat * 4294967296 := by
  rw [BitVec.toNat_or, BitVec.toNat_shiftLeft, Nat.shiftLeft_eq]
  have e2 : hi.toNat * 2 ^ 32 % 2 ^ 64 = hi.toNat * 2 ^ 32 := Nat.mod_eq_of_lt (by omega)
  rw [e2, Nat.or_comm, ← Nat.shiftLeft_eq, ← Nat.shiftLeft_add_eq_or_of_lt hl, Nat.shiftLeft_eq]
  omega

theorem low_toNat (x : BitVec 64) (k : Nat) (m : BitVec 64) (hm : m.toNat = 2 ^ k - 1) :
    (x &&& m).toNat = x.toNat % 2 ^ k := by
  rw [BitVec.toNat_and, hm, Nat.and_two_pow_sub_one_eq_mod]

/-- A byte widened is the value's low eight bits. -/
theorem zext8 (x : BitVec 64) : (x.setWidth 8).setWidth 64 = x &&& 0xff#64 := by
  apply BitVec.eq_of_toNat_eq
  rw [low_toNat x 8 _ (by decide), BitVec.toNat_setWidth, BitVec.toNat_setWidth]
  omega

/-- The two low bytes of a value, joined, are its low sixteen bits. -/
theorem join16_low (x : BitVec 64) :
    (x.setWidth 8).setWidth 64 ||| (((x.sshiftRight 8).setWidth 8).setWidth 64 <<< 8) = x &&& 0xffff#64 := by
  apply BitVec.eq_of_toNat_eq
  rw [pair8, low_toNat x 16 _ (by decide)]
  have b0 := byte_digit x
  have b1 := byte_digit (x.sshiftRight 8)
  rw [BitVec.toInt_sshiftRight, Int.shiftRight_eq_div_pow] at b1
  have c := BitVec.toInt_eq_toNat_cond x
  have hl := x.isLt
  simp only [Nat.reducePow] at *
  split at c <;> omega

/-- The four low bytes of a value, joined, are its low 32 bits. -/
theorem join32_low (x : BitVec 64) :
    join32 (x.setWidth 8) ((x.sshiftRight 8).setWidth 8) ((x.sshiftRight 16).setWidth 8)
      (((x.sshiftRight 16).sshiftRight 8).setWidth 8) = x &&& 0xffffffff#64 := by
  apply BitVec.eq_of_toNat_eq
  have b0 := byte_digit x
  have b1 := byte_digit (x.sshiftRight 8)
  have b2 := byte_digit (x.sshiftRight 16)
  have b3 := byte_digit ((x.sshiftRight 16).sshiftRight 8)
  rw [BitVec.toInt_sshiftRight, Int.shiftRight_eq_div_pow] at b1 b2
  rw [BitVec.toInt_sshiftRight, BitVec.toInt_sshiftRight, Int.shiftRight_eq_div_pow, Int.shiftRight_eq_div_pow] at b3
  have l0 := (x.setWidth 8).isLt
  have l1 := ((x.sshiftRight 8).setWidth 8).isLt
  have l2 := ((x.sshiftRight 16).setWidth 8).isLt
  have l3 := (((x.sshiftRight 16).sshiftRight 8).setWidth 8).isLt
  unfold join32
  rw [pair16 _ _ (by rw [pair8]; omega) (by rw [pair8]; omega), pair8, pair8, low_toNat x 32 _ (by decide)]
  have dg := digits x.toInt
  have c := BitVec.toInt_eq_toNat_cond x
  have hl := x.isLt
  simp only [Nat.reducePow] at *
  split at c <;> omega

/-- The low 32 bits of a value, and of the value shifted down 32, joined, are the value. -/
theorem join64_low (x : BitVec 64) :
    (x &&& 0xffffffff#64) ||| (((x.sshiftRight 32) &&& 0xffffffff#64) <<< 32) = x := by
  apply BitVec.eq_of_toNat_eq
  have e0 := low_toNat x 32 _ (by decide : (0xffffffff#64 : BitVec 64).toNat = 2 ^ 32 - 1)
  have e1 := low_toNat (x.sshiftRight 32) 32 _ (by decide : (0xffffffff#64 : BitVec 64).toNat = 2 ^ 32 - 1)
  rw [pair32 _ _ (by rw [e0]; omega) (by rw [e1]; omega), e0, e1]
  have s := BitVec.toInt_sshiftRight (x := x) (n := 32)
  rw [Int.shiftRight_eq_div_pow] at s
  have c := BitVec.toInt_eq_toNat_cond x
  have c1 := BitVec.toInt_eq_toNat_cond (x.sshiftRight 32)
  have hl := x.isLt
  have hl1 := (x.sshiftRight 32).isLt
  simp only [Nat.reducePow] at *
  split at c <;> split at c1 <;> omega

/-- What the decoder joins the four low bytes of `v` to: the low 32 bits of `v`. -/
theorem joinU_bytes4 (v : I 64) : joinU (low8 v) (low8 (I.shr v (I.lit 64 8))) (low8 (I.shr v (I.lit 64 16)))
    (low8 (I.shr (I.shr v (I.lit 64 16)) (I.lit 64 8))) = ⟨v.bv &&& 0xffffffff#64⟩ := by
  cases v with | mk d =>
  have k : joinU (low8 ⟨d⟩) (low8 (I.shr ⟨d⟩ (I.lit 64 8))) (low8 (I.shr ⟨d⟩ (I.lit 64 16)))
      (low8 (I.shr (I.shr ⟨d⟩ (I.lit 64 16)) (I.lit 64 8))) =
      ⟨join32 ((d &&& 255#64).signExtend 8) ((d.sshiftRight 8 &&& 255#64).signExtend 8)
        ((d.sshiftRight 16 &&& 255#64).signExtend 8) (((d.sshiftRight 16).sshiftRight 8 &&& 255#64).signExtend 8)⟩ := by
    kernel_rfl
  rw [k, low8_bv, low8_bv, low8_bv, low8_bv, join32_low]

theorem imm8_val (v : I 64) (old : U 64) :
    immModel .I8 old (U.widen 64 (low8 v)) = movSpec .I8 old (I.wrapU 64 v) := by
  cases v with | mk d => cases old with | mk o =>
  have k : immModel .I8 ⟨o⟩ (U.widen 64 (low8 ⟨d⟩)) =
      ⟨(o &&& 0xffffffffffffff00#64) ||| ((((d &&& 255#64).signExtend 8).setWidth 64) &&& 0xff#64)⟩ := by kernel_rfl
  have e : movSpec .I8 ⟨o⟩ (I.wrapU 64 ⟨d⟩) = ⟨(o &&& 0xffffffffffffff00#64) ||| (d &&& 0xff#64)⟩ := by
    simp [movSpec, I.wrapU]
  rw [k, e, low8_bv, zext8, BitVec.and_assoc, BitVec.and_self]

theorem imm16_val (v : I 64) (old : U 64) :
    immModel .I16 old (joinU2 (low8 v) (low8 (I.shr v (I.lit 64 8)))) = movSpec .I16 old (I.wrapU 64 v) := by
  cases v with | mk d => cases old with | mk o =>
  have k : immModel .I16 ⟨o⟩ (joinU2 (low8 ⟨d⟩) (low8 (I.shr ⟨d⟩ (I.lit 64 8)))) =
      ⟨(o &&& 0xffffffffffff0000#64) ||| ((((d &&& 255#64).signExtend 8).setWidth 64 |||
        (((d.sshiftRight 8 &&& 255#64).signExtend 8).setWidth 64 <<< 8)) &&& 0xffff#64)⟩ := by kernel_rfl
  have e : movSpec .I16 ⟨o⟩ (I.wrapU 64 ⟨d⟩) = ⟨(o &&& 0xffffffffffff0000#64) ||| (d &&& 0xffff#64)⟩ := by
    simp [movSpec, I.wrapU]
  rw [k, e, low8_bv, low8_bv, join16_low, BitVec.and_assoc, BitVec.and_self]

theorem imm32_val (v : I 64) (old : U 64) :
    immModel .I32 old (joinU (low8 v) (low8 (I.shr v (I.lit 64 8))) (low8 (I.shr v (I.lit 64 16)))
      (low8 (I.shr (I.shr v (I.lit 64 16)) (I.lit 64 8)))) = movSpec .I32 old (I.wrapU 64 v) := by
  rw [joinU_bytes4]
  simp [immModel, movSpec, I.wrapU, U.and, U.lit, BitVec.and_assoc]

theorem small_lt (d : BitVec 64) (h1 : (0#64).sle d = true) (h2 : d.sle 4294967295#64 = true) : d.toNat < 2 ^ 32 := by
  simp only [BitVec.sle, decide_eq_true_eq] at h1 h2
  have a1 : (0#64 : BitVec 64).toInt = 0 := by decide
  have a2 : (4294967295#64 : BitVec 64).toInt = 4294967295 := by decide
  rw [a1] at h1; rw [a2] at h2
  have c := BitVec.toInt_eq_toNat_cond d
  have hl := d.isLt
  split at c <;> omega

/-- A 64-bit constant that fits 32 bits unsigned is one the 32-bit move takes. -/
theorem small_imm_ok (v : I 64) (hs : small v = true) : x64.imm_ok .I32 v = .ok true := by
  simp only [small, Bool.and_eq_true] at hs
  have g : I.le (I.lit 64 (-2147483648)) v = true := by
    have h1 := hs.1
    simp only [I.le, BitVec.sle, decide_eq_true_eq] at h1 ⊢
    have a1 : (I.lit 64 0).bv.toInt = 0 := by decide
    have a2 : (I.lit 64 (-2147483648)).bv.toInt = -2147483648 := by decide
    rw [a1] at h1; rw [a2]
    omega
  have e : x64.imm_ok .I32 v = .ok (I.le (I.lit 64 (-2147483648)) v && I.le v (I.lit 64 4294967295)) := rfl
  rw [e, g, hs.2]; rfl

theorem immZ_val (v : I 64) (hs : small v = true) (old : U 64) :
    immModel .I32 old (joinU (low8 v) (low8 (I.shr v (I.lit 64 8))) (low8 (I.shr v (I.lit 64 16)))
      (low8 (I.shr (I.shr v (I.lit 64 16)) (I.lit 64 8)))) = movSpec .I64 old (I.wrapU 64 v) := by
  rw [joinU_bytes4]
  simp only [small, Bool.and_eq_true, I.le] at hs
  have e := mask32 v.bv (small_lt v.bv hs.1 hs.2)
  simp [immModel, movSpec, I.wrapU, U.and, U.lit, e]

theorem immS_val (v : I 64) (hx : signed32 v = true) (old : U 64) :
    immModel .I64 old (val (x64m.sext_val (joinU (low8 v) (low8 (I.shr v (I.lit 64 8))) (low8 (I.shr v (I.lit 64 16)))
      (low8 (I.shr (I.shr v (I.lit 64 16)) (I.lit 64 8)))) (I.lit 64 4))) = movSpec .I64 old (I.wrapU 64 v) := by
  have h32 : x64.fits_i32 v = .ok true := by
    have e : x64.fits_i32 v = .ok (signed32 v) := rfl
    rw [e, hx]
  have e := disp32_bytes v h32
  unfold disp32Of at e
  have e' := congrArg I.bv e
  simp only [U.wrapI, BitVec.setWidth_eq] at e'
  simp only [immModel, movSpec, I.wrapU, BitVec.signExtend_eq]
  rw [← e']

theorem imm64_val (v : I 64) (old : U 64) :
    immModel .I64 old (joinU8 (low8 v) (low8 (I.shr v (I.lit 64 8))) (low8 (I.shr v (I.lit 64 16)))
      (low8 (I.shr (I.shr v (I.lit 64 16)) (I.lit 64 8)))
      (low8 (I.shr v (I.lit 64 32))) (low8 (I.shr (I.shr v (I.lit 64 32)) (I.lit 64 8)))
      (low8 (I.shr (I.shr v (I.lit 64 32)) (I.lit 64 16)))
      (low8 (I.shr (I.shr (I.shr v (I.lit 64 32)) (I.lit 64 16)) (I.lit 64 8)))) = movSpec .I64 old (I.wrapU 64 v) := by
  unfold joinU8
  rw [joinU_bytes4, joinU_bytes4]
  cases v with | mk d =>
  have k : U.or ⟨d &&& 0xffffffff#64⟩ (U.shl ⟨(I.shr ⟨d⟩ (I.lit 64 32)).bv &&& 0xffffffff#64⟩ (U.lit 64 32)) =
      ⟨(d &&& 0xffffffff#64) ||| (((d.sshiftRight 32) &&& 0xffffffff#64) <<< 32)⟩ := by kernel_rfl
  have e : immModel .I64 old ⟨d⟩ = movSpec .I64 old (I.wrapU 64 ⟨d⟩) := by simp [immModel, movSpec, I.wrapU]
  show immModel .I64 old (U.or ⟨d &&& 0xffffffff#64⟩ (U.shl ⟨(I.shr ⟨d⟩ (I.lit 64 32)).bv &&& 0xffffffff#64⟩ (U.lit 64 32))) = _
  rw [k, join64_low, e]

/-- A machine that holds `bs` alone takes a step and has `bs` at its `rip`. -/
def Alone (bs : List (U 8)) : Prop := ∀ st, Steps (onlyCode bs st) ∧ CodeAt (onlyCode bs st) bs

theorem alone8 : ∀ (d : Fin 16) (x : U 8), Alone (withImm .I8 d (I.lit 64 1) [x]) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x st; refine ⟨⟨?_, ?_, ?_, ?_⟩, codeAt_padded _ _ ?_ ?_ ?_⟩ <;> kernel_rfl)

theorem alone16 : ∀ (d : Fin 16) (x0 x1 : U 8), Alone (withImm .I16 d (I.lit 64 1) [x0, x1]) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x0 x1 st; refine ⟨⟨?_, ?_, ?_, ?_⟩, codeAt_padded _ _ ?_ ?_ ?_⟩ <;> kernel_rfl)

theorem alone32 : ∀ (d : Fin 16) (x0 x1 x2 x3 : U 8), Alone (withImm .I32 d (I.lit 64 1) [x0, x1, x2, x3]) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x0 x1 x2 x3 st; refine ⟨⟨?_, ?_, ?_, ?_⟩, codeAt_padded _ _ ?_ ?_ ?_⟩ <;> kernel_rfl)

theorem aloneS : ∀ (d : Fin 16) (x0 x1 x2 x3 : U 8), Alone (withImm .I64 d (I.lit 64 (-1)) [x0, x1, x2, x3]) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x0 x1 x2 x3 st; refine ⟨⟨?_, ?_, ?_, ?_⟩, codeAt_padded _ _ ?_ ?_ ?_⟩ <;> kernel_rfl)

theorem alone64 : ∀ (d : Fin 16) (x0 x1 x2 x3 x4 x5 x6 x7 : U 8),
    Alone (withImm .I64 d (I.lit 64 1099511627776) [x0, x1, x2, x3, x4, x5, x6, x7]) := by
  refine fin16 ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ ?_ <;>
  (intro x0 x1 x2 x3 x4 x5 x6 x7 st; refine ⟨⟨?_, ?_, ?_, ?_⟩, codeAt_padded _ _ ?_ ?_ ?_⟩ <;> kernel_rfl)

/-- `bs` is what `x64::mov_ri` writes for the move, runs as the move, and can stand alone. -/
structure Form (t : x64.Ty) (d : Fin 16) (v : I 64) (bs : List (U 8)) : Prop where
  bytes : movRI t d v = .ok { bytes := ⟨bs⟩ }
  runs : RunsAs bs (immed (movSpec t) d (I.wrapU 64 v))
  alone : Alone bs

theorem runs_as (bs : List (U 8)) (f g : U 64 → U 64 → U 64) (d : Fin 16) (im w : U 64)
    (h : ∀ old, f old im = g old w) (hr : RunsAs bs (immed f d im)) : RunsAs bs (immed g d w) := by
  have e : immed f d im = immed g d w := by
    funext m len
    simp only [immed, h]
  rw [← e]
  exact hr

/-- The immediates `x64::mov_ri` takes at width `t`: any at 64 bits, else those of `x64::imm_ok`. -/
def Takes (t : x64.Ty) (v : I 64) : Prop := t = .I64 ∨ x64.imm_ok t v = .ok true

/-- `Takes` can be met at every width: by 1. -/
theorem takes_one (t : x64.Ty) (ht : gprWidth t) : Takes t (I.lit 64 1) := by
  rcases ht with rfl | rfl | rfl | rfl
  · exact Or.inr (by kernel_rfl)
  · exact Or.inr (by kernel_rfl)
  · exact Or.inr (by kernel_rfl)
  · exact Or.inl rfl

theorem mov_ri_form (t : x64.Ty) (ht : gprWidth t) (d : Fin 16) (v : I 64) (hv : Takes t v) : ∃ bs, Form t d v bs := by
  rcases ht with rfl | rfl | rfl | rfl
  · have h := hv.resolve_left (by intro e; cases e)
    exact ⟨_, mov_ri_bytes8 d v h, runs_as _ _ _ d _ _ (imm8_val v) (mov_ri_runs8 d _), alone8 d _⟩
  · have h := hv.resolve_left (by intro e; cases e)
    exact ⟨_, mov_ri_bytes16 d v h, runs_as _ _ _ d _ _ (imm16_val v) (mov_ri_runs16 d _ _), alone16 d _ _⟩
  · have h := hv.resolve_left (by intro e; cases e)
    exact ⟨_, mov_ri_bytes32 d v h, runs_as _ _ _ d _ _ (imm32_val v) (mov_ri_runs32 d _ _ _ _), alone32 d _ _ _ _⟩
  · cases hs : small v
    · cases hx : signed32 v
      · exact ⟨_, mov_ri_bytes64 d v hs hx, runs_as _ _ _ d _ _ (imm64_val v) (mov_ri_runs64 d _ _ _ _ _ _ _ _),
          alone64 d _ _ _ _ _ _ _ _⟩
      · exact ⟨_, mov_ri_bytesS d v hs hx, runs_as _ _ _ d _ _ (immS_val v hx) (mov_ri_runsS d _ _ _ _),
          aloneS d _ _ _ _⟩
    · exact ⟨_, mov_ri_bytesZ d v hs (small_imm_ok v hs), runs_as _ _ _ d _ _ (immZ_val v hs) (mov_ri_runs32 d _ _ _ _),
        alone32 d _ _ _ _⟩

/-- For every width `t` of a general register, register `d`, constant `v` the width takes, and
machine `m` that takes a step and has at its `rip` the bytes `x64::mov_ri` writes for the move: one
`x64m::step` leaves `d` with `movSpec t` of what it held and `v` (all of `v` at 64 bits; its low 32
bits, the high half cleared, at 32; its low 16 or 8 bits, the rest kept, at 16 and 8), passes the
instruction, spends one unit of fuel, and changes nothing else. -/
theorem mov_ri_sets (t : x64.Ty) (ht : gprWidth t) (d : Fin 16) (v : I 64) (hv : Takes t v)
    (m : x64m.Machine) (hs : Steps m) (hc : CodeAt m (bytesOf (movRI t d v))) :
    succeeds (movRI t d v) = true ∧
    x64m.step m = .ok (immed (movSpec t) d (I.wrapU 64 v) (spent m) (bytesOf (movRI t d v)).length) := by
  obtain ⟨bs, hb, hr, _⟩ := mov_ri_form t ht d v hv
  have hbytes : bytesOf (movRI t d v) = bs := by rw [hb]; rfl
  rw [hbytes] at hc ⊢
  exact ⟨by rw [hb]; rfl, step_of_runs bs _ hr m hs hc⟩

/-- The conditions of `mov_ri_sets` can be met: a machine holding the move alone takes a step and
has the move's bytes at its `rip`. -/
theorem mov_ri_alone (t : x64.Ty) (ht : gprWidth t) (d : Fin 16) (v : I 64) (hv : Takes t v) (st : x64m.Machine) :
    Steps (onlyCode (bytesOf (movRI t d v)) st) ∧
    CodeAt (onlyCode (bytesOf (movRI t d v)) st) (bytesOf (movRI t d v)) := by
  obtain ⟨bs, hb, _, ha⟩ := mov_ri_form t ht d v hv
  have hbytes : bytesOf (movRI t d v) = bs := by rw [hb]; rfl
  rw [hbytes]
  exact ha st

end Proofs

#print axioms Proofs.mov_ri_sets
#print axioms Proofs.mov_ri_alone

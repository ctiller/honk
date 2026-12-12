import Honk
import Kernel
import X64m
import X64enc
/-!
Displacements: what `x64m`'s decoder makes of the bytes `x64`'s encoder
writes for one. A displacement that fits a byte is the sign extension of
its low byte (`disp8_low8`), and one that fits 32 bits is the sign
extension of its four low bytes joined (`disp32_bytes`), both with the
model's own `sext_val` and the joins of `fetch_u16` and `fetch_u32`.

The byte case is checked on all 256 bytes. The four-byte case is
arithmetic: the bytes are the base-256 digits of the displacement's low 32
bits (`byte_digit`, `digits`), joining them by shifts and ors adds them
(`pair8`, `pair16`), and the model's sign extension subtracts 2^32 where
bit 31 is set (`sext32_toInt`).
-/
namespace Proofs
open Honk

/-- What a computation that ends in no Check gives. -/
def val [Inhabited α] (e : M α) : α :=
  match e with
  | .ok v => v
  | .error _ => default

/-- The low byte of a displacement, as `x64::put8` writes it. -/
def low8 (disp : I 64) : U 8 := I.wrapU 8 (I.and disp (I.lit 64 255))

/-- The displacement the decoder makes of one byte, in the model's words. -/
def disp8Of (x : U 8) : I 64 := U.wrapI 64 (val (x64m.sext_val (U.widen 64 x) (I.lit 64 1)))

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

theorem and_pow (a i : Nat) : a &&& 2 ^ i = if a.testBit i then 2 ^ i else 0 := by
  apply Nat.eq_of_testBit_eq
  intro j
  rw [Nat.testBit_and, Nat.testBit_two_pow]
  by_cases e : i = j
  · subst e
    by_cases h : a.testBit i <;> simp [h]
  · by_cases h : a.testBit i <;> simp [h, e]

theorem mask32 (v : BitVec 64) (hv : v.toNat < 2 ^ 32) : v &&& 0xffffffff#64 = v := by
  apply BitVec.eq_of_toNat_eq
  have : (0xffffffff#64 : BitVec 64).toNat = 2 ^ 32 - 1 := by decide
  rw [BitVec.toNat_and, this, Nat.and_two_pow_sub_one_eq_mod]
  omega

theorem sign32 (v : BitVec 64) : ((v &&& 0x80000000#64) != 0#64) = decide (v.toNat / 2 ^ 31 % 2 = 1) := by
  have e : (v &&& 0x80000000#64).toNat = if v.toNat.testBit 31 then 2 ^ 31 else 0 := by
    have : (0x80000000#64 : BitVec 64).toNat = 2 ^ 31 := by decide
    rw [BitVec.toNat_and, this, and_pow]
  rw [Nat.testBit_eq_decide_div_mod_eq] at e
  by_cases h : v.toNat / 2 ^ 31 % 2 = 1
  · simp only [h, decide_true, if_true] at e ⊢
    simp only [bne_iff_ne, ne_eq]
    intro hz
    rw [hz] at e
    simp at e
  · simp only [h, decide_false] at e ⊢
    simp only [bne_eq_false_iff_eq]
    exact BitVec.eq_of_toNat_eq (by simpa using e)

theorem high32 (v : BitVec 64) (hv : v.toNat < 2 ^ 32) : (v ||| ~~~0xffffffff#64).toNat = v.toNat + (2 ^ 64 - 2 ^ 32) := by
  have : (~~~(0xffffffff#64 : BitVec 64)).toNat = (2 ^ 32 - 1) <<< 32 := by decide
  rw [BitVec.toNat_or, this, Nat.or_comm, ← Nat.shiftLeft_add_eq_or_of_lt hv]
  have : (2 ^ 32 - 1) <<< 32 = 2 ^ 64 - 2 ^ 32 := by decide
  omega

/-- Sign extension from 32 bits as the model computes it, on a value below 2^32. -/
theorem sext32_toInt (v : BitVec 64) (hv : v.toNat < 2 ^ 32) :
    (if ((v &&& 0xffffffff#64) &&& 0x80000000#64) != 0#64 then (v &&& 0xffffffff#64) ||| ~~~0xffffffff#64
      else v &&& 0xffffffff#64).toInt = if v.toNat < 2 ^ 31 then (v.toNat : Int) else (v.toNat : Int) - 2 ^ 32 := by
  rw [mask32 v hv, sign32]
  by_cases h : v.toNat / 2 ^ 31 % 2 = 1
  · simp only [h, decide_true, if_true]
    have c := BitVec.toInt_eq_toNat_cond (v ||| ~~~0xffffffff#64)
    rw [high32 v hv] at c
    rw [c]
    have : ¬ v.toNat < 2 ^ 31 := by omega
    simp only [this, if_false]
    split <;> omega
  · simp only [h, decide_false, Bool.false_eq_true, if_false]
    have c := BitVec.toInt_eq_toNat_cond v
    rw [c]
    have : v.toNat < 2 ^ 31 := by omega
    simp only [this, if_true]
    split <;> omega

theorem pair8 (x0 x1 : BitVec 8) :
    ((x0.setWidth 64) ||| ((x1.setWidth 64) <<< 8)).toNat = x0.toNat + x1.toNat * 256 := by
  have h0 := x0.isLt
  have h1 := x1.isLt
  rw [BitVec.toNat_or, BitVec.toNat_shiftLeft, BitVec.toNat_setWidth, BitVec.toNat_setWidth]
  have e0 : x0.toNat % 2 ^ 64 = x0.toNat := Nat.mod_eq_of_lt (by omega)
  have e1 : x1.toNat % 2 ^ 64 = x1.toNat := Nat.mod_eq_of_lt (by omega)
  rw [e0, e1, Nat.shiftLeft_eq]
  have e2 : x1.toNat * 2 ^ 8 % 2 ^ 64 = x1.toNat * 2 ^ 8 := Nat.mod_eq_of_lt (by omega)
  rw [e2, Nat.or_comm, ← Nat.shiftLeft_eq, ← Nat.shiftLeft_add_eq_or_of_lt h0, Nat.shiftLeft_eq]
  omega

theorem pair16 (lo hi : BitVec 64) (hl : lo.toNat < 2 ^ 16) (hh : hi.toNat < 2 ^ 16) :
    (lo ||| (hi <<< 16)).toNat = lo.toNat + hi.toNat * 65536 := by
  rw [BitVec.toNat_or, BitVec.toNat_shiftLeft, Nat.shiftLeft_eq]
  have e2 : hi.toNat * 2 ^ 16 % 2 ^ 64 = hi.toNat * 2 ^ 16 := Nat.mod_eq_of_lt (by omega)
  rw [e2, Nat.or_comm, ← Nat.shiftLeft_eq, ← Nat.shiftLeft_add_eq_or_of_lt hl, Nat.shiftLeft_eq]
  omega

/-- A byte of a 64-bit value, as a digit of its signed value. -/
theorem byte_digit (x : BitVec 64) : ((x.setWidth 8).toNat : Int) = x.toInt % 256 := by
  have c := BitVec.toInt_eq_toNat_cond x
  have hl := x.isLt
  rw [BitVec.toNat_setWidth, c]
  split <;> omega

theorem digits (D : Int) :
    D % 256 + ((D / 256) % 256) * 256 + ((D / 65536) % 256 + (((D / 65536) / 256) % 256) * 256) * 65536 =
      D % 4294967296 := by
  omega


theorem low8_bv (x : BitVec 64) : (x &&& 255#64).signExtend 8 = x.setWidth 8 := by
  rw [BitVec.signExtend_eq_setWidth_of_le _ (by decide), trunc_and]

/-- Sign extension from 32 bits, as the model computes it. -/
def sext32 (v : BitVec 64) : BitVec 64 :=
  if ((v &&& 0xffffffff#64) &&& 0x80000000#64) != 0#64 then (v &&& 0xffffffff#64) ||| ~~~0xffffffff#64
  else v &&& 0xffffffff#64

/-- Four bytes as the decoder joins them. -/
def join32 (y0 y1 y2 y3 : BitVec 8) : BitVec 64 :=
  ((y0.setWidth 64) ||| ((y1.setWidth 64) <<< 8)) ||| (((y2.setWidth 64) ||| ((y3.setWidth 64) <<< 8)) <<< 16)

/-- A value that fits 32 bits is the sign extension of its four low bytes joined. -/
theorem bits32 (d : BitVec 64) (h1 : (-2147483648#64).sle d = true) (h2 : d.sle 2147483647#64 = true) :
    sext32 (join32 (d.setWidth 8) ((d.sshiftRight 8).setWidth 8) ((d.sshiftRight 16).setWidth 8)
      (((d.sshiftRight 16).sshiftRight 8).setWidth 8)) = d := by
  apply BitVec.eq_of_toInt_eq
  have b0 := byte_digit d
  have b1 := byte_digit (d.sshiftRight 8)
  have b2 := byte_digit (d.sshiftRight 16)
  have b3 := byte_digit ((d.sshiftRight 16).sshiftRight 8)
  rw [BitVec.toInt_sshiftRight, Int.shiftRight_eq_div_pow] at b1 b2
  rw [BitVec.toInt_sshiftRight, BitVec.toInt_sshiftRight, Int.shiftRight_eq_div_pow, Int.shiftRight_eq_div_pow] at b3
  have l0 := (d.setWidth 8).isLt
  have l1 := ((d.sshiftRight 8).setWidth 8).isLt
  have l2 := ((d.sshiftRight 16).setWidth 8).isLt
  have l3 := (((d.sshiftRight 16).sshiftRight 8).setWidth 8).isLt
  have hv : (join32 (d.setWidth 8) ((d.sshiftRight 8).setWidth 8) ((d.sshiftRight 16).setWidth 8)
      (((d.sshiftRight 16).sshiftRight 8).setWidth 8)).toNat =
      (d.setWidth 8).toNat + ((d.sshiftRight 8).setWidth 8).toNat * 256 +
        (((d.sshiftRight 16).setWidth 8).toNat + (((d.sshiftRight 16).sshiftRight 8).setWidth 8).toNat * 256) * 65536 := by
    unfold join32
    rw [pair16 _ _ (by rw [pair8]; omega) (by rw [pair8]; omega), pair8, pair8]
  simp only [BitVec.sle, decide_eq_true_eq] at h1 h2
  have a1 : (-2147483648#64 : BitVec 64).toInt = -2147483648 := by decide
  have a2 : (2147483647#64 : BitVec 64).toInt = 2147483647 := by decide
  rw [a1] at h1; rw [a2] at h2
  have dg := digits d.toInt
  unfold sext32
  rw [sext32_toInt _ (by rw [hv]; omega), hv]
  simp only [Int.reducePow, Nat.reducePow] at *
  split <;> omega


/-- Four bytes as `x64m::fetch_u32` joins them. -/
def joinU (x0 x1 x2 x3 : U 8) : U 64 :=
  U.or (U.or (U.widen 64 x0) (U.shl (U.widen 64 x1) (U.lit 64 8)))
    (U.shl (U.or (U.widen 64 x2) (U.shl (U.widen 64 x3) (U.lit 64 8))) (U.lit 64 16))

/-- The displacement the decoder makes of four bytes, in the model's words. -/
def disp32Of (x0 x1 x2 x3 : U 8) : I 64 := U.wrapI 64 (val (x64m.sext_val (joinU x0 x1 x2 x3) (I.lit 64 4)))

theorem sext_val4 (V : U 64) : val (x64m.sext_val V (I.lit 64 4)) =
    (if (U.and (U.and V (U.lit 64 4294967295)) (U.lit 64 2147483648)) != U.lit 64 0
      then U.or (U.and V (U.lit 64 4294967295)) (U.not (U.lit 64 4294967295)) else U.and V (U.lit 64 4294967295)) := by
  kernel_rfl

theorem U.bne_bv {n : Nat} (a b : U n) : (a != b) = (a.bv != b.bv) := by
  cases a with | mk x => cases b with | mk y =>
  by_cases h : x = y
  · subst h; simp
  · have : (U.mk x) ≠ (U.mk y) := fun e => h (U.mk.inj e)
    rw [bne_iff_ne.mpr this, bne_iff_ne.mpr h]

theorem disp32Of_eq (x0 x1 x2 x3 : U 8) : disp32Of x0 x1 x2 x3 = ⟨sext32 (join32 x0.bv x1.bv x2.bv x3.bv)⟩ := by
  unfold disp32Of
  rw [sext_val4, U.bne_bv]
  have e8 : (8#64 : BitVec 64).toNat % 64 = 8 := by decide
  have e16 : (16#64 : BitVec 64).toNat % 64 = 16 := by decide
  simp only [joinU, U.wrapI, U.and, U.or, U.not, U.shl, U.widen, U.lit, sext32, join32, e8, e16]
  split <;> rename_i hc <;> simp [hc]


/-- A displacement that fits 32 bits is what the decoder makes of its four low bytes, as
`x64::put32` writes them. -/
theorem disp32_bytes (disp : I 64) (h32 : x64.fits_i32 disp = .ok true) :
    disp32Of (low8 disp) (low8 (I.shr disp (I.lit 64 8))) (low8 (I.shr disp (I.lit 64 16)))
      (low8 (I.shr (I.shr disp (I.lit 64 16)) (I.lit 64 8))) = disp := by
  rw [disp32Of_eq]
  have h : (I.le (I.lit 64 (-2147483648)) disp && I.le disp (I.lit 64 2147483647)) = true := by
    have := h32
    simp only [x64.fits_i32] at this
    exact Except.ok.inj this
  simp only [Bool.and_eq_true, I.le] at h
  cases disp with
  | mk d =>
    have k0 : (low8 ⟨d⟩).bv = (d &&& 255#64).signExtend 8 := by kernel_rfl
    have k1 : (low8 (I.shr ⟨d⟩ (I.lit 64 8))).bv = (d.sshiftRight 8 &&& 255#64).signExtend 8 := by kernel_rfl
    have k2 : (low8 (I.shr ⟨d⟩ (I.lit 64 16))).bv = (d.sshiftRight 16 &&& 255#64).signExtend 8 := by kernel_rfl
    have k3 : (low8 (I.shr (I.shr ⟨d⟩ (I.lit 64 16)) (I.lit 64 8))).bv =
        ((d.sshiftRight 16).sshiftRight 8 &&& 255#64).signExtend 8 := by kernel_rfl
    rw [k0, k1, k2, k3, low8_bv, low8_bv, low8_bv, low8_bv]
    exact congrArg I.mk (bits32 d h.1 h.2)

end Proofs

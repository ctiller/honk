import Layout
/-!
One byte of a laid-out machine's memory, read and written: where the
first region covering an address grants what is asked, `x64m::write_byte`
writes the byte at the address's place in that region and changes nothing
else (`write_byte_in`), the machine stays laid out (`laid_wrote`), and
`x64m::read_byte` gives a byte that was written, the machine unchanged
(`read_byte_in`). `x64m::read_mem` and `write_mem` are loops of these.
-/
namespace Proofs
open Honk

theorem setA_in {α : Type} (xs : Array α) (v : I 64) (x : α) (h0 : 0 ≤ v.bv.toInt) (h1 : v.bv.toInt.toNat < xs.size) :
    Honk.setA xs v x = .ok (xs.setIfInBounds v.bv.toInt.toNat x) := by
  simp only [Honk.setA, h0, h1, and_self, dite_true]
  show Except.ok _ = Except.ok _
  congr 1
  simp [Array.setIfInBounds, h1]

/-- The machine with the byte at index `i` of its memory written as `v`. -/
def wrote (m : x64m.Machine) (i : Nat) (v : U 8) : x64m.Machine :=
  { m with mem := m.mem.setIfInBounds i v, written := m.written.setIfInBounds i true }

theorem laid_wrote (m : x64m.Machine) (i : Nat) (v : U 8) (h : Laid m) : Laid (wrote m i v) := by
  refine ⟨?_, ?_, ?_⟩
  · intro r hr hd
    have := h.regions r hr hd
    simpa [wrote] using this
  · simpa [wrote] using h.written
  · simpa [wrote] using h.small

/-- On a laid-out machine whose first region covering `a` is `r`, writable: `x64m::write_byte`
writes the byte at `a`'s place in `r` and nothing else. -/
theorem write_byte_in (m : x64m.Machine) (a : U 64) (v : U 8) (pre post : List x64m.Region) (r : x64m.Region)
    (h : Laid m) (hreg : m.regions.toList = pre ++ r :: post) (hpre : ∀ q ∈ pre, Covers q a = false)
    (hin : Covers r a = true) (hp : Grants r x64m.PERM_W = true) :
    x64m.write_byte m a v = .ok (true, wrote m (placeIn r a).bv.toInt.toNat v) := by
  obtain ⟨hv, hin'⟩ := find_byte_in m a x64m.PERM_W pre post r h hreg hpre hin hp
  have hlt : I.lt (placeIn r a) (I.lit 64 0) = false := by
    have z : (I.lit 64 0).bv.toInt = 0 := by decide
    have nn := hin'.1
    simp only [I.lt, BitVec.slt, z, decide_eq_false_iff_not]
    omega
  have hm := setA_in m.mem (placeIn r a) v hin'.1 hin'.2
  have hw := setA_in m.written (placeIn r a) true hin'.1 (by rw [h.written]; exact hin'.2)
  unfold x64m.write_byte
  simp only [hv, ok_bind, hlt, hm, hw]
  rfl

/-- There, a byte that was written is what `x64m::read_byte` gives, the machine unchanged. -/
theorem read_byte_in (m : x64m.Machine) (a : U 64) (p : I 64) (pre post : List x64m.Region) (r : x64m.Region)
    (b : U 8) (h : Laid m) (hreg : m.regions.toList = pre ++ r :: post) (hpre : ∀ q ∈ pre, Covers q a = false)
    (hin : Covers r a = true) (hp : Grants r p = true)
    (hw : m.written[(placeIn r a).bv.toInt.toNat]? = some true)
    (hb : m.mem[(placeIn r a).bv.toInt.toNat]? = some b) :
    x64m.read_byte m a p = .ok (b, true, m) := by
  obtain ⟨hv, hin'⟩ := find_byte_in m a p pre post r h hreg hpre hin hp
  have hlt : I.lt (placeIn r a) (I.lit 64 0) = false := by
    have z : (I.lit 64 0).bv.toInt = 0 := by decide
    have nn := hin'.1
    simp only [I.lt, BitVec.slt, z, decide_eq_false_iff_not]
    omega
  have hw' := idxA_in m.written (placeIn r a) hin'.1 (by rw [h.written]; exact hin'.2)
  have hm' := idxA_in m.mem (placeIn r a) hin'.1 hin'.2
  have ew : m.written[(placeIn r a).bv.toInt.toNat]'(by rw [h.written]; exact hin'.2) = true := by
    have := Array.getElem?_eq_getElem (xs := m.written) (i := (placeIn r a).bv.toInt.toNat) (by rw [h.written]; exact hin'.2)
    rw [this] at hw
    exact Option.some.inj hw
  have eb : m.mem[(placeIn r a).bv.toInt.toNat]'hin'.2 = b := by
    have := Array.getElem?_eq_getElem (xs := m.mem) (i := (placeIn r a).bv.toInt.toNat) hin'.2
    rw [this] at hb
    exact Option.some.inj hb
  unfold x64m.read_byte
  simp only [hv, ok_bind, hlt, hw', hm', ew, eb]
  rfl

end Proofs

#print axioms Proofs.write_byte_in
#print axioms Proofs.read_byte_in

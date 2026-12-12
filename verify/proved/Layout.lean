import Honk
import Kernel
import X64m
import Step
import Window
import MovRR
/-!
A machine's bytes, from its layout. On a machine whose regions lie within
its memory (`Laid`), `x64m::find_byte` and `peek_exec` end in no Check
(`find_byte_total`, `readable_of_laid`), and where the first region
covering an address is executable and holds a written byte there,
`peek_exec` gives that byte (`find_byte_in`, `peek_in`). With
`Window.lean` that is the instruction theorems' condition `CodeAt`
(`codeAt_of_region`).

`find_byte` walks the regions; the proofs are inductions over them.
-/
namespace Proofs
open Honk

/-- An offset within a region's length, added to the region's place in memory, stays in memory. -/
theorem add_off (d x len : BitVec 64) (n : Nat) (hd : (0#64).sle d = true) (hx : x.ult len = true)
    (hn : d.toInt + len.toNat ≤ n) (hn2 : n < 2 ^ 62) :
    BitVec.saddOverflow d x = false ∧ 0 ≤ (d + x).toInt ∧ (d + x).toInt.toNat < n := by
  have cd := BitVec.toInt_eq_toNat_cond d
  have cx := BitVec.toInt_eq_toNat_cond x
  have cs := BitVec.toInt_eq_toNat_cond (d + x)
  have hs := BitVec.toNat_add d x
  have ld := d.isLt
  have lx := x.isLt
  have ll := len.isLt
  simp only [BitVec.sle, BitVec.ult, decide_eq_true_eq] at hd hx
  have z : (0#64 : BitVec 64).toInt = 0 := by decide
  rw [z] at hd
  simp only [BitVec.saddOverflow, Bool.or_eq_false_iff, decide_eq_false_iff_not]
  by_cases p1 : 2 * d.toNat < 2 ^ 64 <;> by_cases p2 : 2 * x.toNat < 2 ^ 64 <;>
    by_cases p3 : 2 * (d + x).toNat < 2 ^ 64 <;>
    simp only [p1, p2, p3, if_true, if_false] at cd cx cs <;>
    simp only [Nat.reduceSub, Int.reducePow, Nat.reducePow] at * <;>
    omega

theorem lit0 : (I.lit 64 0).bv = 0#64 := by kernel_rfl

/-- A region that holds memory holds it within the machine's. -/
def RegionOk (m : x64m.Machine) (r : x64m.Region) : Prop :=
  I.le (I.lit 64 0) r.data_off = true → r.data_off.bv.toInt + r.len.bv.toNat ≤ m.mem.size

/-- The machine's regions lie within its memory, which says of every byte whether it was written. -/
structure Laid (m : x64m.Machine) : Prop where
  regions : ∀ r ∈ m.regions.toList, RegionOk m r
  written : m.written.size = m.mem.size
  small : m.mem.size < 2 ^ 62

/-- `v` indexes the machine's memory. -/
def InMem (m : x64m.Machine) (v : I 64) : Prop := 0 ≤ v.bv.toInt ∧ v.bv.toInt.toNat < m.mem.size

/-- `x64m::find_byte` ends in no Check on a laid-out machine: it gives -1 or an index into memory. -/
theorem find_byte_total (m : x64m.Machine) (a : U 64) (p : I 64) (h : Laid m) :
    ∃ v, x64m.find_byte m a p = .ok v ∧ (v = I.lit 64 (-1) ∨ InMem m v) := by
  unfold x64m.find_byte
  rw [← Array.forIn_toList]
  have hl := h.regions
  generalize m.regions.toList = l at hl
  induction l with
  | nil => exact ⟨I.lit 64 (-1), rfl, Or.inl rfl⟩
  | cons r l ih =>
    have ih := ih (fun q hq => hl q (List.mem_cons_of_mem _ hq))
    have hr := hl r List.mem_cons_self
    simp only [List.forIn_cons]
    by_cases c1 : (r.base.le a && (a.sub r.base).lt r.len) = true
    · by_cases c2 : (r.perm.and p == p && (I.lit 64 0).le r.data_off) = true
      · have hle : (I.lit 64 0).le r.data_off = true := (Bool.and_eq_true _ _ |>.mp c2).2
        have hlt : (a.sub r.base).lt r.len = true := (Bool.and_eq_true _ _ |>.mp c1).2
        have hle' : (0#64).sle r.data_off.bv = true := by rw [← lit0]; exact hle
        have ao := add_off r.data_off.bv (a.bv - r.base.bv) r.len.bv m.mem.size hle' hlt (hr hle) h.small
        have hadd : r.data_off.add (U.wrapI 64 (a.sub r.base)) =
            .ok ⟨r.data_off.bv + (a.bv - r.base.bv)⟩ := by
          simp only [I.add, U.wrapI, U.sub, BitVec.setWidth_eq, ao.1]
          rfl
        simp only [c1, c2, if_true, hadd, ok_bind]
        exact ⟨_, rfl, Or.inr ⟨ao.2.1, ao.2.2⟩⟩
      · simp only [c1, c2, if_true, if_false]
        exact ⟨I.lit 64 (-1), rfl, Or.inl rfl⟩
    · simp only [c1, if_false]
      exact ih

theorem idxA_in {α : Type} (xs : Array α) (v : I 64) (h0 : 0 ≤ v.bv.toInt) (h1 : v.bv.toInt.toNat < xs.size) :
    Honk.idxA xs v = .ok (xs[v.bv.toInt.toNat]'h1) := by
  simp [Honk.idxA, h0, h1]
  rfl

/-- On a laid-out machine `x64m::peek_exec` ends in no Check at any address. -/
theorem readable_of_laid (m : x64m.Machine) (h : Laid m) : Readable m := by
  intro a
  obtain ⟨v, hv, hcase⟩ := find_byte_total m a x64m.PERM_X h
  unfold x64m.peek_exec
  rw [hv]
  simp only [ok_bind]
  rcases hcase with rfl | hin
  · exact ⟨(U.lit 8 0, false), rfl⟩
  · have hlt : I.lt v (I.lit 64 0) = false := by
      have z : (I.lit 64 0).bv.toInt = 0 := by decide
      have nn := hin.1
      simp only [I.lt, BitVec.slt, z, decide_eq_false_iff_not]
      omega
    have hw := idxA_in m.written v hin.1 (by rw [h.written]; exact hin.2)
    have hm := idxA_in m.mem v hin.1 hin.2
    simp only [hlt, hw, hm, ok_bind]
    generalize m.written[v.bv.toInt.toNat]'(by rw [h.written]; exact hin.2) = wb
    cases wb <;> exact ⟨_, rfl⟩

/-- The address `a` lies in the region `r`. -/
def Covers (r : x64m.Region) (a : U 64) : Bool := U.le r.base a && U.lt (U.sub a r.base) r.len

/-- The region `r` holds memory that may be used as `p` asks. -/
def Grants (r : x64m.Region) (p : I 64) : Bool := (I.and r.perm p == p) && I.le (I.lit 64 0) r.data_off

/-- Where `a` lies in `r`: the index in the machine's memory. -/
def placeIn (r : x64m.Region) (a : U 64) : I 64 := ⟨r.data_off.bv + (a.bv - r.base.bv)⟩

/-- On a laid-out machine whose first region covering `a` is `r`, which grants `p`,
`x64m::find_byte` gives `a`'s place in `r`, an index into memory. -/
theorem find_byte_in (m : x64m.Machine) (a : U 64) (p : I 64) (pre post : List x64m.Region) (r : x64m.Region)
    (h : Laid m) (hreg : m.regions.toList = pre ++ r :: post) (hpre : ∀ q ∈ pre, Covers q a = false)
    (hin : Covers r a = true) (hp : Grants r p = true) :
    x64m.find_byte m a p = .ok (placeIn r a) ∧ InMem m (placeIn r a) := by
  have hr : RegionOk m r := h.regions r (by rw [hreg]; simp)
  have hle : (I.lit 64 0).le r.data_off = true := (Bool.and_eq_true _ _ |>.mp hp).2
  have hlt : (a.sub r.base).lt r.len = true := (Bool.and_eq_true _ _ |>.mp hin).2
  have hle' : (0#64).sle r.data_off.bv = true := by rw [← lit0]; exact hle
  have ao := add_off r.data_off.bv (a.bv - r.base.bv) r.len.bv m.mem.size hle' hlt (hr hle) h.small
  refine ⟨?_, ao.2.1, ao.2.2⟩
  have hadd : r.data_off.add (U.wrapI 64 (a.sub r.base)) = .ok (placeIn r a) := by
    simp only [I.add, U.wrapI, U.sub, BitVec.setWidth_eq, ao.1]
    rfl
  unfold x64m.find_byte
  rw [← Array.forIn_toList, hreg]
  clear hreg
  induction pre with
  | nil =>
    have c1 : (r.base.le a && (a.sub r.base).lt r.len) = true := hin
    have c2 : (r.perm.and p == p && (I.lit 64 0).le r.data_off) = true := hp
    simp only [List.nil_append, List.forIn_cons, c1, c2, if_true, hadd, ok_bind]
    rfl
  | cons q pre ih =>
    have c1 : (q.base.le a && (a.sub q.base).lt q.len) = false := hpre q List.mem_cons_self
    simp only [List.cons_append, List.forIn_cons, c1]
    exact ih (fun x hx => hpre x (List.mem_cons_of_mem _ hx))

/-- There, where the byte was written, `x64m::peek_exec` gives it. -/
theorem peek_in (m : x64m.Machine) (a : U 64) (pre post : List x64m.Region) (r : x64m.Region) (b : U 8)
    (h : Laid m) (hreg : m.regions.toList = pre ++ r :: post) (hpre : ∀ q ∈ pre, Covers q a = false)
    (hin : Covers r a = true) (hp : Grants r x64m.PERM_X = true)
    (hw : m.written[(placeIn r a).bv.toInt.toNat]? = some true)
    (hb : m.mem[(placeIn r a).bv.toInt.toNat]? = some b) :
    x64m.peek_exec m a = .ok (b, true) := by
  obtain ⟨hv, hin'⟩ := find_byte_in m a x64m.PERM_X pre post r h hreg hpre hin hp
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
  unfold x64m.peek_exec
  rw [hv]
  simp only [ok_bind, hlt, hw', hm', ew, eb]
  rfl

/-- On a laid-out machine whose first region covering each of the 15-or-fewer addresses from `rip`
is `r`, executable, holding the bytes `bs` there, written: the machine's window at `rip` starts
with `bs`. -/
theorem codeAt_of_region (m : x64m.Machine) (bs : List (U 8)) (pre post : List x64m.Region) (r : x64m.Region)
    (h : Laid m) (hreg : m.regions.toList = pre ++ r :: post) (hp : Grants r x64m.PERM_X = true)
    (hl : bs.length ≤ 15)
    (hb : ∀ k (hk : k < bs.length),
      (∀ q ∈ pre, Covers q (past m.rip k) = false) ∧ Covers r (past m.rip k) = true ∧
      m.written[(placeIn r (past m.rip k)).bv.toInt.toNat]? = some true ∧
      m.mem[(placeIn r (past m.rip k)).bv.toInt.toNat]? = some bs[k]) :
    CodeAt m bs :=
  codeAt_of_bytes m bs (readable_of_laid m h)
    (fun k hk => peek_in m (past m.rip k) pre post r bs[k] h hreg (hb k hk).1 (hb k hk).2.1 hp
      (hb k hk).2.2.1 (hb k hk).2.2.2) hl

/-- `Laid` can be met: a machine that holds its code alone (`onlyCode`) is laid out. -/
theorem laid_alone (code : List (U 8)) (st : x64m.Machine) (hc : code.length < 2 ^ 62) :
    Laid (onlyCode code st) := by
  refine ⟨?_, ?_, ?_⟩
  · intro r hr _
    simp only [onlyCode, List.mem_singleton] at hr
    subst hr
    have z : (I.lit 64 0).bv.toInt = 0 := by decide
    simp only [z, U.lit, BitVec.toNat_ofNat, Int.zero_add]
    simp only [onlyCode]
    have e : (⟨code⟩ : Array (U 8)).size = code.length := rfl
    omega
  · simp [onlyCode]
  · simpa [onlyCode] using hc

end Proofs

#print axioms Proofs.codeAt_of_region
#print axioms Proofs.laid_alone

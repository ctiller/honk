import Bytes
/-!
`x64m::read_mem` and `write_mem` on a laid-out machine. Where the first
region covering each byte of a range is one region that grants what is
asked, `write_mem` writes the value's bytes at their places in it, low
byte first, and nothing else (`write_mem_in`), and `read_mem` gives the
written bytes there joined, low byte first, leaving the machine as it was
(`read_mem_in`). Both hold for every size: the proofs are inductions over
the loops, with the machine general where it changes.
-/
namespace Proofs
open Honk

/-- Every byte of a range is found, so `x64m::check_range` passes and leaves the machine as it was. -/
theorem check_range_ok (m : x64m.Machine) (addr : U 64) (size p : I 64)
    (hk : ∀ k ∈ Honk.irange (I.lit 64 0) size,
      ∃ v, x64m.find_byte m (U.add addr (I.wrapU 64 k)) p = .ok v ∧ I.lt v (I.lit 64 0) = false) :
    x64m.check_range m addr size p = .ok (true, m) := by
  unfold x64m.check_range
  generalize Honk.irange (I.lit 64 0) size = l at hk
  induction l with
  | nil => rfl
  | cons k l ih =>
    obtain ⟨v, hv, hlt⟩ := hk k List.mem_cons_self
    simp only [List.forIn_cons, hv, ok_bind, hlt]
    exact ih (fun x hx => hk x (List.mem_cons_of_mem _ hx))

theorem not_below {m : x64m.Machine} {v : I 64} (h : InMem m v) : I.lt v (I.lit 64 0) = false := by
  have z : (I.lit 64 0).bv.toInt = 0 := by decide
  have nn := h.1
  simp only [I.lt, BitVec.slt, z, decide_eq_false_iff_not]
  omega

/-- Byte `k` of `val`, as `x64m::write_mem` takes it. -/
def byteAt (val : U 64) (k : I 64) : U 8 :=
  U.wrapU 8 (U.and (U.shr val (I.wrapU 64 ⟨(I.lit 64 8).bv * k.bv⟩)) (U.lit 64 255))

/-- The machine with, for each `k` of the list in turn, byte `k` of `val` written at `addr + k`'s
place in the region `r`. -/
def wroteAll (m : x64m.Machine) (r : x64m.Region) (addr val : U 64) : List (I 64) → x64m.Machine
  | [] => m
  | k :: l => wroteAll (wrote m (placeIn r (U.add addr (I.wrapU 64 k))).bv.toInt.toNat (byteAt val k)) r addr val l

/-- On a laid-out machine, where the first region covering each byte of a range is `r`, writable:
`x64m::write_mem` writes the bytes of `val` at their places in `r`, low byte first, and nothing else. -/
theorem write_mem_in (m : x64m.Machine) (addr : U 64) (size : I 64) (val : U 64)
    (pre post : List x64m.Region) (r : x64m.Region)
    (h : Laid m) (hreg : m.regions.toList = pre ++ r :: post) (hp : Grants r x64m.PERM_W = true)
    (hk : ∀ k ∈ Honk.irange (I.lit 64 0) size,
      (∀ q ∈ pre, Covers q (U.add addr (I.wrapU 64 k)) = false) ∧ Covers r (U.add addr (I.wrapU 64 k)) = true ∧
      I.mul (I.lit 64 8) k = .ok ⟨(I.lit 64 8).bv * k.bv⟩) :
    x64m.write_mem m addr size val = .ok (true, wroteAll m r addr val (Honk.irange (I.lit 64 0) size)) := by
  have hcr := check_range_ok m addr size x64m.PERM_W (fun k hk' => by
    obtain ⟨hv, hin⟩ := find_byte_in m _ x64m.PERM_W pre post r h hreg (hk k hk').1 (hk k hk').2.1 hp
    exact ⟨_, hv, not_below hin⟩)
  unfold x64m.write_mem
  simp only [hcr, ok_bind, Bool.not_true, Bool.false_eq_true, if_false]
  clear hcr
  generalize Honk.irange (I.lit 64 0) size = l at hk
  induction l generalizing m with
  | nil => rfl
  | cons k l ih =>
    obtain ⟨hpre, hin, hmul⟩ := hk k List.mem_cons_self
    have hw := write_byte_in m (U.add addr (I.wrapU 64 k)) (byteAt val k) pre post r h hreg hpre hin hp
    unfold byteAt at hw
    simp only [List.forIn_cons, hmul, hw, ok_bind, Bool.not_true, Bool.false_eq_true, if_false]
    exact ih _ (laid_wrote m _ _ h) hreg (fun x hx => hk x (List.mem_cons_of_mem _ hx))

/-- The bytes `bs k`, for each `k` of the list in turn, joined onto `v` as `x64m::read_mem` joins them. -/
def joinAll (bs : I 64 → U 8) : U 64 → List (I 64) → U 64
  | v, [] => v
  | v, k :: l => joinAll bs (U.or v (U.shl (U.widen 64 (bs k)) (I.wrapU 64 ⟨(I.lit 64 8).bv * k.bv⟩))) l

/-- On a laid-out machine, where the first region covering each byte of a range is `r`, readable,
and holds the written byte `bs k` at `addr + k`: `x64m::read_mem` gives those bytes joined, low
byte first, and leaves the machine as it was. -/
theorem read_mem_in (m : x64m.Machine) (addr : U 64) (size : I 64) (bs : I 64 → U 8)
    (pre post : List x64m.Region) (r : x64m.Region)
    (h : Laid m) (hreg : m.regions.toList = pre ++ r :: post) (hp : Grants r x64m.PERM_R = true)
    (hk : ∀ k ∈ Honk.irange (I.lit 64 0) size,
      (∀ q ∈ pre, Covers q (U.add addr (I.wrapU 64 k)) = false) ∧ Covers r (U.add addr (I.wrapU 64 k)) = true ∧
      I.mul (I.lit 64 8) k = .ok ⟨(I.lit 64 8).bv * k.bv⟩ ∧
      m.written[(placeIn r (U.add addr (I.wrapU 64 k))).bv.toInt.toNat]? = some true ∧
      m.mem[(placeIn r (U.add addr (I.wrapU 64 k))).bv.toInt.toNat]? = some (bs k)) :
    x64m.read_mem m addr size = .ok (joinAll bs (U.lit 64 0) (Honk.irange (I.lit 64 0) size), true, m) := by
  have hcr := check_range_ok m addr size x64m.PERM_R (fun k hk' => by
    obtain ⟨hv, hin⟩ := find_byte_in m _ x64m.PERM_R pre post r h hreg (hk k hk').1 (hk k hk').2.1 hp
    exact ⟨_, hv, not_below hin⟩)
  unfold x64m.read_mem
  simp only [hcr, ok_bind, Bool.not_true, Bool.false_eq_true, if_false]
  clear hcr
  generalize Honk.irange (I.lit 64 0) size = l at hk
  have e : (U.lit 64 0 : U 64) = id (U.lit 64 0) := rfl
  rw (occs := .pos [1]) [e]
  conv => rhs; rw [e]
  generalize id (U.lit 64 0) = v
  induction l generalizing v with
  | nil => rfl
  | cons k l ih =>
    obtain ⟨hpre, hin, hmul, hw, hb⟩ := hk k List.mem_cons_self
    have hr := read_byte_in m (U.add addr (I.wrapU 64 k)) x64m.PERM_R pre post r (bs k) h hreg hpre hin hp hw hb
    simp only [List.forIn_cons, hr, hmul, ok_bind, pure_bind, Bool.not_true, Bool.false_eq_true, if_false]
    exact ih (fun x hx => hk x (List.mem_cons_of_mem _ hx)) _

theorem laid_wroteAll (m : x64m.Machine) (r : x64m.Region) (addr val : U 64) (l : List (I 64)) (h : Laid m) :
    Laid (wroteAll m r addr val l) := by
  induction l generalizing m with
  | nil => exact h
  | cons k l ih => exact ih _ (laid_wrote m _ _ h)

theorem wroteAll_regions (m : x64m.Machine) (r : x64m.Region) (addr val : U 64) (l : List (I 64)) :
    (wroteAll m r addr val l).regions = m.regions := by
  induction l generalizing m with
  | nil => rfl
  | cons k l ih => exact ih _

end Proofs

#print axioms Proofs.write_mem_in
#print axioms Proofs.read_mem_in

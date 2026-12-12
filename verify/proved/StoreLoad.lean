import Mem
import MovMem
/-!
The store and the load, down to memory: `mov_mr_stores` and `mov_rm_loads`
(`MovMem.lean`) say one step is `x64m::write_mem` or `read_mem`;
`Mem.lean` says what those do on a laid-out machine. Together: one step of
the store writes the register's low bytes at their places in a writable
region (`mov_mr_writes`), and one step of the load leaves the register
with the written bytes of a readable region joined (`mov_rm_reads`).
-/
namespace Proofs
open Honk

theorem laid_spent (m : x64m.Machine) (h : Laid m) : Laid (spent m) := ⟨h.regions, h.written, h.small⟩

/-- The address a store or load through register `b` with displacement `disp` names. -/
def addrOf (m : x64m.Machine) (b : Fin 16) (disp : I 64) : U 64 := U.add (I.wrapU 64 disp) m.regs[b]

theorem irange_1 : Honk.irange (I.lit 64 0) (I.lit 64 1) = [I.lit 64 0] := by kernel_rfl
theorem irange_2 : Honk.irange (I.lit 64 0) (I.lit 64 2) = [I.lit 64 0, I.lit 64 1] := by kernel_rfl
theorem irange_4 : Honk.irange (I.lit 64 0) (I.lit 64 4) = [I.lit 64 0, I.lit 64 1, I.lit 64 2, I.lit 64 3] := by
  kernel_rfl
theorem irange_8 : Honk.irange (I.lit 64 0) (I.lit 64 8) =
    [I.lit 64 0, I.lit 64 1, I.lit 64 2, I.lit 64 3, I.lit 64 4, I.lit 64 5, I.lit 64 6, I.lit 64 7] := by
  kernel_rfl

/-- The shift of each byte of a width is computed without a Check. -/
theorem mul8 (t : x64.Ty) (ht : gprWidth t) : ∀ k ∈ Honk.irange (I.lit 64 0) (sizeOf t),
    I.mul (I.lit 64 8) k = .ok ⟨(I.lit 64 8).bv * k.bv⟩ := by
  rcases ht with rfl | rfl | rfl | rfl <;> intro k hk
  · rw [show sizeOf x64.Ty.I8 = I.lit 64 1 from rfl, irange_1] at hk
    simp only [List.mem_cons, List.mem_nil_iff, or_false] at hk
    subst hk; kernel_rfl
  · rw [show sizeOf x64.Ty.I16 = I.lit 64 2 from rfl, irange_2] at hk
    simp only [List.mem_cons, List.mem_nil_iff, or_false] at hk
    rcases hk with rfl | rfl <;> kernel_rfl
  · rw [show sizeOf x64.Ty.I32 = I.lit 64 4 from rfl, irange_4] at hk
    simp only [List.mem_cons, List.mem_nil_iff, or_false] at hk
    rcases hk with rfl | rfl | rfl | rfl <;> kernel_rfl
  · rw [show sizeOf x64.Ty.I64 = I.lit 64 8 from rfl, irange_8] at hk
    simp only [List.mem_cons, List.mem_nil_iff, or_false] at hk
    rcases hk with rfl | rfl | rfl | rfl | rfl | rfl | rfl | rfl <;> kernel_rfl

/-- The store, with its effect on memory: for every width, registers, displacement the encoder
takes, and laid-out machine that takes a step, has the store's bytes at its `rip`, and whose first
region covering each byte of the stored range is one writable region: one `x64m::step` writes the
low bytes of the register at their places in that region, low byte first, passes the instruction,
spends one unit of fuel, and changes nothing else. -/
theorem mov_mr_writes (t : x64.Ty) (ht : gprWidth t) (b r : Fin 16) (disp : I 64)
    (h32 : x64.fits_i32 disp = .ok true) (m : x64m.Machine) (hs : Steps m)
    (hc : CodeAt m (bytesOf (movMR t b r disp)))
    (pre post : List x64m.Region) (reg : x64m.Region) (hl : Laid m)
    (hreg : m.regions.toList = pre ++ reg :: post) (hp : Grants reg x64m.PERM_W = true)
    (hk : ∀ k ∈ Honk.irange (I.lit 64 0) (sizeOf t),
      (∀ q ∈ pre, Covers q (U.add (addrOf m b disp) (I.wrapU 64 k)) = false) ∧
      Covers reg (U.add (addrOf m b disp) (I.wrapU 64 k)) = true) :
    x64m.step m = .ok { wroteAll (spent m) reg (addrOf m b disp) (lowBits t m.regs[r])
        (Honk.irange (I.lit 64 0) (sizeOf t)) with
      rip := U.add m.rip (U.lit 64 (bytesOf (movMR t b r disp)).length) } := by
  have hw := write_mem_in (spent m) (addrOf m b disp) (sizeOf t) (lowBits t m.regs[r]) pre post reg
    (laid_spent m hl) hreg hp (fun k hk' => ⟨(hk k hk').1, (hk k hk').2, mul8 t ht k hk'⟩)
  rw [(mov_mr_stores t ht b r disp h32 m hs hc).2]
  unfold storeMem
  have e : U.add (I.wrapU 64 disp) (spent m).regs[b] = addrOf m b disp := rfl
  have e2 : (spent m).regs[r] = m.regs[r] := rfl
  rw [e, e2, hw]
  rfl

/-- The load, with what it reads: for every width, registers, displacement the encoder takes, and
laid-out machine that takes a step, has the load's bytes at its `rip`, and whose first region
covering each byte of the range is one readable region holding the written bytes `bs`: one
`x64m::step` leaves the register with those bytes joined, low byte first, at its width, passes
the instruction, spends one unit of fuel, and changes nothing else. -/
theorem mov_rm_reads (t : x64.Ty) (ht : gprWidth t) (r b : Fin 16) (disp : I 64)
    (h32 : x64.fits_i32 disp = .ok true) (m : x64m.Machine) (hs : Steps m)
    (hc : CodeAt m (bytesOf (movRM t r b disp)))
    (pre post : List x64m.Region) (reg : x64m.Region) (hl : Laid m)
    (hreg : m.regions.toList = pre ++ reg :: post) (hp : Grants reg x64m.PERM_R = true) (bs : I 64 → U 8)
    (hk : ∀ k ∈ Honk.irange (I.lit 64 0) (sizeOf t),
      (∀ q ∈ pre, Covers q (U.add (addrOf m b disp) (I.wrapU 64 k)) = false) ∧
      Covers reg (U.add (addrOf m b disp) (I.wrapU 64 k)) = true ∧
      m.written[(placeIn reg (U.add (addrOf m b disp) (I.wrapU 64 k))).bv.toInt.toNat]? = some true ∧
      m.mem[(placeIn reg (U.add (addrOf m b disp) (I.wrapU 64 k))).bv.toInt.toNat]? = some (bs k)) :
    x64m.step m = .ok { spent m with
      regs := m.regs.set r (writeLow t m.regs[r] (joinAll bs (U.lit 64 0) (Honk.irange (I.lit 64 0) (sizeOf t)))),
      rip := U.add m.rip (U.lit 64 (bytesOf (movRM t r b disp)).length) } := by
  have hr := read_mem_in (spent m) (addrOf m b disp) (sizeOf t) bs pre post reg
    (laid_spent m hl) hreg hp (fun k hk' =>
      ⟨(hk k hk').1, (hk k hk').2.1, mul8 t ht k hk', (hk k hk').2.2.1, (hk k hk').2.2.2⟩)
  rw [(mov_rm_loads t ht r b disp h32 m hs hc).2]
  unfold loadMem
  have e : U.add (I.wrapU 64 disp) (spent m).regs[b] = addrOf m b disp := rfl
  rw [e, hr]
  rfl

end Proofs

#print axioms Proofs.mov_mr_writes
#print axioms Proofs.mov_rm_reads

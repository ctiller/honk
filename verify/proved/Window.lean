import Honk
import Kernel
import X64m
import Step
/-!
The window of a machine, from its bytes: where `x64m::peek_exec` gives the
bytes `bs` at an address and those after it (`HasCode`), and gives some
answer at every address (`Readable`), the machine's window there starts
with `bs` (`codeAt_of_bytes`). So the instruction theorems' condition
`CodeAt` follows from facts about single bytes of memory.
-/
namespace Proofs
open Honk

/-- The address `k` bytes past `base`, as `x64m::window` computes it. -/
def past (base : U 64) (k : Nat) : U 64 := U.add base (I.wrapU 64 (I.lit 64 k))

/-- `x64m::peek_exec` ends in no Check at any address: the machine's regions lie within its memory. -/
def Readable (m : x64m.Machine) : Prop := ∀ a, ∃ r, x64m.peek_exec m a = .ok r

/-- The machine holds the bytes `bs` at `addr`, mapped, executable and written. -/
def HasCode (m : x64m.Machine) (addr : U 64) (bs : List (U 8)) : Prop :=
  ∀ k (hk : k < bs.length), x64m.peek_exec m (past addr k) = .ok (bs[k], true)

theorem irange15 : Honk.irange (I.lit 64 0) (I.lit 64 15) =
    [I.lit 64 0, I.lit 64 1, I.lit 64 2, I.lit 64 3, I.lit 64 4, I.lit 64 5, I.lit 64 6, I.lit 64 7, I.lit 64 8,
      I.lit 64 9, I.lit 64 10, I.lit 64 11, I.lit 64 12, I.lit 64 13, I.lit 64 14] := by
  kernel_rfl

/-- The window at `base` whose byte `k` is `w k`, readable where `o k`. -/
def windowOf (base : U 64) (w : Nat → U 8) (o : Nat → Bool) : x64m.Fetch :=
  { base := base
    win := ⟨⟨(List.range 15).map w⟩, by simp⟩
    ok := ⟨⟨(List.range 15).map o⟩, by simp⟩ }

/-- The window is what `peek_exec` gives at each of its 15 addresses. -/
theorem window_of (m : x64m.Machine) (base : U 64) (w : Nat → U 8) (o : Nat → Bool)
    (h : ∀ k, k < 15 → x64m.peek_exec m (past base k) = .ok (w k, o k)) :
    x64m.window m base = .ok (windowOf base w o) := by
  have h0 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 0))) = .ok (w 0, o 0) := h 0 (by decide)
  have h1 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 1))) = .ok (w 1, o 1) := h 1 (by decide)
  have h2 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 2))) = .ok (w 2, o 2) := h 2 (by decide)
  have h3 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 3))) = .ok (w 3, o 3) := h 3 (by decide)
  have h4 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 4))) = .ok (w 4, o 4) := h 4 (by decide)
  have h5 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 5))) = .ok (w 5, o 5) := h 5 (by decide)
  have h6 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 6))) = .ok (w 6, o 6) := h 6 (by decide)
  have h7 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 7))) = .ok (w 7, o 7) := h 7 (by decide)
  have h8 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 8))) = .ok (w 8, o 8) := h 8 (by decide)
  have h9 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 9))) = .ok (w 9, o 9) := h 9 (by decide)
  have h10 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 10))) = .ok (w 10, o 10) := h 10 (by decide)
  have h11 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 11))) = .ok (w 11, o 11) := h 11 (by decide)
  have h12 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 12))) = .ok (w 12, o 12) := h 12 (by decide)
  have h13 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 13))) = .ok (w 13, o 13) := h 13 (by decide)
  have h14 : x64m.peek_exec m (U.add base (I.wrapU 64 (I.lit 64 14))) = .ok (w 14, o 14) := h 14 (by decide)
  unfold x64m.window
  rw [irange15]
  simp only [List.forIn_cons, List.forIn_nil, h0, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, ok_bind]
  kernel_rfl

theorem take_eq_of_getElem {α : Type} (W bs : List α) (hl : bs.length ≤ W.length)
    (h : ∀ k (hk : k < bs.length), W[k]'(by omega) = bs[k]) : W.take bs.length = bs := by
  apply List.ext_getElem
  · simp; omega
  · intro k h1 h2
    rw [List.getElem_take]
    exact h k h2

theorem vec_eq {α : Type} (L L' : List α) (e : L = L') (p : (⟨L⟩ : Array α).size = 15) (p' : (⟨L'⟩ : Array α).size = 15) :
    (⟨⟨L⟩, p⟩ : Vector α 15) = ⟨⟨L'⟩, p'⟩ := by
  subst e
  rfl

/-- Where the machine holds `bs` at its `rip` and `peek_exec` answers everywhere, its window at
`rip` starts with `bs`. -/
theorem codeAt_of_bytes (m : x64m.Machine) (bs : List (U 8)) (hr : Readable m) (hc : HasCode m m.rip bs)
    (hl : bs.length ≤ 15) : CodeAt m bs := by
  let w : Nat → U 8 := fun k => (Classical.choose (hr (past m.rip k))).1
  let o : Nat → Bool := fun k => (Classical.choose (hr (past m.rip k))).2
  have hw : ∀ k, x64m.peek_exec m (past m.rip k) = .ok (w k, o k) := fun k =>
    Classical.choose_spec (hr (past m.rip k))
  have hwin := window_of m m.rip w o (fun k _ => hw k)
  have hk : ∀ k (h : k < bs.length), w k = bs[k] ∧ o k = true := by
    intro k h
    have e := (hw k).symm.trans (hc k h)
    have e' := Except.ok.inj e
    exact ⟨congrArg Prod.fst e', congrArg Prod.snd e'⟩
  have eW : bs ++ ((List.range 15).map w).drop bs.length = (List.range 15).map w := by
    have t := take_eq_of_getElem ((List.range 15).map w) bs (by simpa using hl) (by
      intro k h
      simp only [List.getElem_map, List.getElem_range]
      exact (hk k h).1)
    calc bs ++ ((List.range 15).map w).drop bs.length
        = ((List.range 15).map w).take bs.length ++ ((List.range 15).map w).drop bs.length := by rw [t]
      _ = (List.range 15).map w := List.take_append_drop _ _
  have eO : bs.map (fun _ => true) ++ ((List.range 15).map o).drop bs.length = (List.range 15).map o := by
    have t := take_eq_of_getElem ((List.range 15).map o) (bs.map (fun _ => true)) (by simpa using hl) (by
      intro k h
      have h' : k < bs.length := by simpa using h
      simp only [List.getElem_map, List.getElem_range]
      exact (hk k h').2)
    rw [List.length_map] at t
    calc bs.map (fun _ => true) ++ ((List.range 15).map o).drop bs.length
        = ((List.range 15).map o).take bs.length ++ ((List.range 15).map o).drop bs.length := by rw [t]
      _ = (List.range 15).map o := List.take_append_drop _ _
  refine ⟨((List.range 15).map w).drop bs.length, ((List.range 15).map o).drop bs.length,
    by rw [eW]; simp, by rw [eO]; simp, ?_⟩
  rw [hwin]
  congr 1
  unfold windowOf fetchOf
  simp only [x64m.Fetch.mk.injEq, true_and]
  exact ⟨vec_eq _ _ eW.symm _ _, vec_eq _ _ eO.symm _ _⟩

end Proofs

#print axioms Proofs.codeAt_of_bytes

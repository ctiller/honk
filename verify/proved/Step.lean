import Honk
import Kernel
import X64m
/-!
One step of the machine model, for any machine: where the machine is
running and the window at its `rip` (`x64m::window`, the bytes the decoder
may read) is `f`, a step executes what `f` decodes to
(`step_decoded`). Decoding reads the window and no machine, so what an
instruction's bytes decode to is found by running the decoder on them
(`kernel_rfl`), whatever else the machine holds.
-/
namespace Proofs
open Honk

/-- A window at `base` whose first bytes are `bs`, readable, and whose rest (`tl`, `otl`) is anything. -/
def fetchOf (base : U 64) (bs tl : List (U 8)) (otl : List Bool) (h : (bs ++ tl).length = 15)
    (ho : (bs.map (fun _ => true) ++ otl).length = 15) : x64m.Fetch :=
  { base := base, win := ⟨⟨bs ++ tl⟩, h⟩, ok := ⟨⟨bs.map (fun _ => true) ++ otl⟩, ho⟩ }

/-- The machine's code at `rip` starts with the bytes `bs`: its window there does. -/
def CodeAt (m : x64m.Machine) (bs : List (U 8)) : Prop :=
  ∃ tl otl h ho, x64m.window m m.rip = .ok (fetchOf m.rip bs tl otl h ho)

/-- What follows `bs` in a window that holds nothing more. -/
def pad (bs : List (U 8)) (x : α) : List α := List.replicate (15 - bs.length) x

theorem codeAt_padded (m : x64m.Machine) (bs : List (U 8)) (h ho)
    (hw : x64m.window m m.rip = .ok (fetchOf m.rip bs (pad bs (U.lit 8 0)) (pad bs false) h ho)) : CodeAt m bs :=
  ⟨_, _, h, ho, hw⟩

/-- What the window `f` decodes to. -/
def decoded (f : x64m.Fetch) : x64m.Insn :=
  match x64m.decode_window f with
  | .ok (ins, _) => ins
  | .error _ => default

/-- The window `f` decodes to an instruction. -/
def decodes (f : x64m.Fetch) : Bool :=
  match x64m.decode_window f with
  | .ok (ins, _) => ins.fault == x64m.Halt.Running
  | .error _ => false

/-- A machine that takes a step: running, not at its stopping address or in its extern range, with fuel. -/
structure Steps (m : x64m.Machine) : Prop where
  running : m.halt = x64m.Halt.Running
  going : (m.rip == m.stop_rip) = false
  inside : (((U.lt m.extern_lo m.extern_hi) && (U.le m.extern_lo m.rip)) && (U.lt m.rip m.extern_hi)) = false
  fuel : I.le m.fuel (I.lit 64 0) = false

/-- The machine with one unit of fuel spent. -/
def spent (m : x64m.Machine) : x64m.Machine := { m with fuel := ⟨m.fuel.bv - 1#64⟩ }

theorem fuel_spent (x : BitVec 64) (h : x.sle 0#64 = false) : BitVec.ssubOverflow x 1#64 = false := by
  have h1 := BitVec.toInt_lt (x := x)
  simp [BitVec.ssubOverflow, BitVec.sle] at *
  omega

theorem window_spent (m : x64m.Machine) (b : U 64) : x64m.window (spent m) b = x64m.window m b := rfl

theorem turns_succ {β : Type} (f : Unit → β → M (ForInStep β)) (n : Nat) (b : β) :
    Turns.forIn f (n + 1) b = (do
      match ← f () b with
      | .done b => pure b
      | .yield b => Turns.forIn f n b) := rfl

theorem turns_step {β : Type} (f : Unit → β → M (ForInStep β)) (n : Nat) (b : β) (h : n ≠ 0) :
    Turns.forIn f n b = (do
      match ← f () b with
      | .done b => pure b
      | .yield b => Turns.forIn f (n - 1) b) := by
  cases n with
  | zero => exact absurd rfl h
  | succ k => rfl

theorem ok_bind {α β : Type} (v : α) (f : α → M β) : ((Except.ok v : M α) >>= f) = f v := rfl

theorem whileTurns_forIn {β : Type} (f : Unit → β → M (ForInStep β)) (b : β) :
    forIn whileTurns b f = Turns.forIn f 1099511627776 b := rfl

theorem decode_decoded (m : x64m.Machine) (f : x64m.Fetch)
    (hw : x64m.window m m.rip = .ok f) (hd : decodes f = true) :
    x64m.decode m = .ok (decoded f, m) := by
  unfold decodes at hd
  unfold decoded
  cases hdw : x64m.decode_window f with
  | error e => simp [hdw] at hd
  | ok r =>
    obtain ⟨ins, f'⟩ := r
    simp [hdw] at hd
    unfold x64m.decode
    simp only [whileTurns_forIn]
    rw [turns_step _ _ _ (by decide)]
    simp only [hw, ok_bind, hdw, hd]
    simp only [turns_step _ 1099511627775 _ (by decide)]
    simp
    rfl

theorem step_decoded (m : x64m.Machine) (f : x64m.Fetch) (hs : Steps m)
    (hw : x64m.window m m.rip = .ok f) (hd : decodes f = true) :
    x64m.step m = x64m.exec_insn (spent m) (decoded f) := by
  have hfuel : BitVec.ssubOverflow m.fuel.bv (I.lit 64 1).bv = false := fuel_spent _ hs.fuel
  have hsub : I.sub m.fuel (I.lit 64 1) = .ok ⟨m.fuel.bv - 1#64⟩ := by
    simp [I.sub, hfuel]; rfl
  have hdec : x64m.decode (spent m) = .ok (decoded f, spent m) := decode_decoded (spent m) f hw hd
  have hrun : (decoded f).fault = x64m.Halt.Running := by
    unfold decodes at hd
    unfold decoded
    cases hdw : x64m.decode_window f with
    | error e => simp [hdw] at hd
    | ok r => simpa [hdw] using hd
  unfold x64m.step
  simp only [spent, hs.running] at hdec ⊢
  simp [hs.going, hs.inside, hs.fuel, hsub, ok_bind, hdec, hrun]

end Proofs

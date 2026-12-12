/-! Prelude for honkic's output: Honk's checked scalars and arrays in Lean. -/
namespace Honk

inductive Abort where
  | overflow | index | divide | convert | fuel
  deriving Repr, DecidableEq

abbrev M := Except Abort

/-- An unsigned Honk integer of `n` bits. -/
structure U (n : Nat) where
  bv : BitVec n
  deriving DecidableEq, Repr

/-- A signed Honk integer of `n` bits. -/
structure I (n : Nat) where
  bv : BitVec n
  deriving DecidableEq, Repr

instance : OfNat (U n) k := ⟨⟨BitVec.ofNat n k⟩⟩
instance : OfNat (I n) k := ⟨⟨BitVec.ofNat n k⟩⟩

def U.add (a b : U n) : M (U n) :=
  if a.bv.toNat + b.bv.toNat < 2 ^ n then pure ⟨a.bv + b.bv⟩ else throw .overflow
def I.add (a b : I n) : M (I n) :=
  if BitVec.saddOverflow a.bv b.bv then throw .overflow else pure ⟨a.bv + b.bv⟩
def I.sub (a b : I n) : M (I n) :=
  if BitVec.ssubOverflow a.bv b.bv then throw .overflow else pure ⟨a.bv - b.bv⟩

def U.and (a b : U n) : U n := ⟨a.bv &&& b.bv⟩
def U.shr (a : U n) (k : U n) : M (U n) :=
  if k.bv.toNat < n then pure ⟨a.bv >>> k.bv.toNat⟩ else throw .overflow

def I.lt (a b : I n) : Bool := a.bv.slt b.bv
def I.le (a b : I n) : Bool := a.bv.sle b.bv

/-- `a[i]` on a fixed array. -/
def idx (a : Vector α k) (i : I 64) : M α :=
  if h : 0 ≤ i.bv.toInt ∧ i.bv.toInt.toNat < k then pure (a[i.bv.toInt.toNat]'h.2) else throw .index

/-- `a[i] = v` on a fixed array. -/
def setIdx (a : Vector α k) (i : I 64) (v : α) : M (Vector α k) :=
  if h : 0 ≤ i.bv.toInt ∧ i.bv.toInt.toNat < k then pure (a.set i.bv.toInt.toNat v h.2) else throw .index

end Honk

open Honk

/-- machine/x64/state.honk, by hand in honkic's intended form (a spike). -/
structure Machine where
  regs : Vector (U 64) 16
  rip : U 64

/-- fn get_reg(m: const Machine&, idx: i64, size: i64, has_rex: bool) -> u64, the size == 8 path. -/
def get_reg8 (m : Machine) (i : I 64) : M (U 64) := do
  let v ← idx m.regs i
  pure v

/-- fn set_reg, the size == 8 path. -/
def set_reg8 (m : Machine) (i : I 64) (v : U 64) : M Machine := do
  let regs ← setIdx m.regs i v
  pure { m with regs := regs }

/-- mov dst, src at 64 bits. -/
def mov64 (m : Machine) (dst src : I 64) : M Machine := do
  let v ← get_reg8 m src
  set_reg8 m dst v

theorem mov64_moves (m : Machine) (dst src : I 64)
    (hd : 0 ≤ dst.bv.toInt ∧ dst.bv.toInt.toNat < 16) (hs : 0 ≤ src.bv.toInt ∧ src.bv.toInt.toNat < 16) :
    ∃ m', mov64 m dst src = .ok m' ∧ get_reg8 m' dst = get_reg8 m src := by
  simp [mov64, get_reg8, set_reg8, idx, setIdx, hd, hs, bind, Except.bind, pure, Except.pure]

#eval (mov64 { regs := Vector.replicate 16 7, rip := 0 } 3 5).toOption.map (·.regs.toList.length)

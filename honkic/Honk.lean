/-!
Honk's scalars, checks and arrays for the Lean that honkic writes
(targets §5.1): what a Honk operation is, by language §6.2 and §6.3.

* `U n`, `I n`: an unsigned and a signed integer of `n` bits.
* `M`: a computation that may end in a `Check` (language §9.3) or run out
  of the turns honkic gives a `while`.
* Unsigned arithmetic wraps; signed `+ - *`, unary `-` and `min / -1`
  perform `Check::overflow`; `/` and `%` by zero perform `Check::divide`;
  shift counts are masked to the width; `as` performs `Check::convert`
  where the value changes and `as!` wraps.
-/
namespace Honk

inductive Abort where
  | overflow | divide | index | convert | contract | fuel | unreachable
  deriving Repr, DecidableEq, Inhabited

abbrev M := Except Abort

structure U (n : Nat) where
  bv : BitVec n
  deriving DecidableEq, Inhabited

structure I (n : Nat) where
  bv : BitVec n
  deriving DecidableEq, Inhabited

instance : Repr (U n) := ⟨fun x _ => repr x.bv.toNat⟩
instance : Repr (I n) := ⟨fun x _ => repr x.bv.toInt⟩

def U.lit (n k : Nat) : U n := ⟨BitVec.ofNat n k⟩
def I.lit (n : Nat) (k : Int) : I n := ⟨BitVec.ofInt n k⟩

namespace U
variable {n : Nat}
def add (a b : U n) : U n := ⟨a.bv + b.bv⟩
def sub (a b : U n) : U n := ⟨a.bv - b.bv⟩
def mul (a b : U n) : U n := ⟨a.bv * b.bv⟩
def div (a b : U n) : M (U n) := if b.bv = 0 then throw .divide else pure ⟨a.bv / b.bv⟩
def rem (a b : U n) : M (U n) := if b.bv = 0 then throw .divide else pure ⟨a.bv % b.bv⟩
def and (a b : U n) : U n := ⟨a.bv &&& b.bv⟩
def or (a b : U n) : U n := ⟨a.bv ||| b.bv⟩
def xor (a b : U n) : U n := ⟨a.bv ^^^ b.bv⟩
def not (a : U n) : U n := ⟨~~~a.bv⟩
def shl (a k : U n) : U n := ⟨a.bv <<< (k.bv.toNat % n)⟩
def shr (a k : U n) : U n := ⟨a.bv >>> (k.bv.toNat % n)⟩
def lt (a b : U n) : Bool := a.bv.ult b.bv
def le (a b : U n) : Bool := a.bv.ule b.bv
/-- Implicit widening to a wider unsigned type (language §6.3). -/
def widen (m : Nat) (a : U n) : U m := ⟨a.bv.setWidth m⟩
/-- Implicit widening to a strictly wider signed type. -/
def widenI (m : Nat) (a : U n) : I m := ⟨a.bv.setWidth m⟩
/-- `as!`: wraps. -/
def wrapU (m : Nat) (a : U n) : U m := ⟨a.bv.setWidth m⟩
def wrapI (m : Nat) (a : U n) : I m := ⟨a.bv.setWidth m⟩
/-- `as`: `Check::convert` where the value changes. -/
def toU (m : Nat) (a : U n) : M (U m) :=
  if a.bv.toNat < 2 ^ m then pure ⟨a.bv.setWidth m⟩ else throw .convert
def toI (m : Nat) (a : U n) : M (I m) :=
  if a.bv.toNat < 2 ^ (m - 1) then pure ⟨a.bv.setWidth m⟩ else throw .convert
end U

namespace I
variable {n : Nat}
def add (a b : I n) : M (I n) :=
  if BitVec.saddOverflow a.bv b.bv then throw .overflow else pure ⟨a.bv + b.bv⟩
def sub (a b : I n) : M (I n) :=
  if BitVec.ssubOverflow a.bv b.bv then throw .overflow else pure ⟨a.bv - b.bv⟩
def mul (a b : I n) : M (I n) :=
  if BitVec.smulOverflow a.bv b.bv then throw .overflow else pure ⟨a.bv * b.bv⟩
def neg (a : I n) : M (I n) :=
  if BitVec.negOverflow a.bv then throw .overflow else pure ⟨-a.bv⟩
def div (a b : I n) : M (I n) :=
  if b.bv = 0 then throw .divide
  else if BitVec.sdivOverflow a.bv b.bv then throw .overflow
  else pure ⟨a.bv.sdiv b.bv⟩
def rem (a b : I n) : M (I n) := if b.bv = 0 then throw .divide else pure ⟨a.bv.srem b.bv⟩
def and (a b : I n) : I n := ⟨a.bv &&& b.bv⟩
def or (a b : I n) : I n := ⟨a.bv ||| b.bv⟩
def xor (a b : I n) : I n := ⟨a.bv ^^^ b.bv⟩
def not (a : I n) : I n := ⟨~~~a.bv⟩
def shl (a k : I n) : I n := ⟨a.bv <<< (k.bv.toNat % n)⟩
def shr (a k : I n) : I n := ⟨a.bv.sshiftRight (k.bv.toNat % n)⟩
def lt (a b : I n) : Bool := a.bv.slt b.bv
def le (a b : I n) : Bool := a.bv.sle b.bv
def widen (m : Nat) (a : I n) : I m := ⟨a.bv.signExtend m⟩
def wrapU (m : Nat) (a : I n) : U m := ⟨a.bv.signExtend m⟩
def wrapI (m : Nat) (a : I n) : I m := ⟨a.bv.signExtend m⟩
def toU (m : Nat) (a : I n) : M (U m) :=
  if 0 ≤ a.bv.toInt ∧ a.bv.toInt < 2 ^ m then pure ⟨a.bv.signExtend m⟩ else throw .convert
def toI (m : Nat) (a : I n) : M (I m) :=
  if -(2 ^ (m - 1) : Int) ≤ a.bv.toInt ∧ a.bv.toInt < 2 ^ (m - 1) then pure ⟨a.bv.signExtend m⟩
  else throw .convert
end I

/-- `a[i]`: `Check::index` outside the array. -/
def idxV (a : Vector α k) (i : I 64) : M α :=
  if h : 0 ≤ i.bv.toInt ∧ i.bv.toInt.toNat < k then pure (a[i.bv.toInt.toNat]'h.2) else throw .index
def setV (a : Vector α k) (i : I 64) (v : α) : M (Vector α k) :=
  if h : 0 ≤ i.bv.toInt ∧ i.bv.toInt.toNat < k then pure (a.set i.bv.toInt.toNat v h.2) else throw .index
def idxA (a : Array α) (i : I 64) : M α :=
  if h : 0 ≤ i.bv.toInt ∧ i.bv.toInt.toNat < a.size then pure (a[i.bv.toInt.toNat]'h.2) else throw .index
def setA (a : Array α) (i : I 64) (v : α) : M (Array α) :=
  if h : 0 ≤ i.bv.toInt ∧ i.bv.toInt.toNat < a.size then pure (a.set i.bv.toInt.toNat v h.2) else throw .index
def lenA (a : Array α) : I 64 := ⟨BitVec.ofNat 64 a.size⟩
/-- `a[lo..hi]`: `Check::range` (reported as index) outside the array. -/
def sliceA (a : Array α) (lo hi : I 64) : M (Array α) :=
  if 0 ≤ lo.bv.toInt ∧ lo.bv.toInt ≤ hi.bv.toInt ∧ hi.bv.toInt.toNat ≤ a.size
  then pure (a.extract lo.bv.toInt.toNat hi.bv.toInt.toNat) else throw .index

/-- `lo..hi` of a `for`: each index in turn. -/
def irange (lo hi : I 64) : List (I 64) :=
  (List.range (hi.bv.toInt - lo.bv.toInt).toNat).map fun k => ⟨lo.bv + BitVec.ofNat 64 k⟩

/-- The turns of a `while`: a loop honkic writes as `for _ in Honk.whileTurns`, which ends when its
body breaks, and after `whileTurns.n` turns otherwise (the computation is then `Abort.fuel`). It is a
structural recursion on the turns left, so that Lean's kernel can run it. -/
structure Turns where
  n : Nat

def Turns.forIn {m : Type u → Type v} [Monad m] {β : Type u} (f : Unit → β → m (ForInStep β)) : Nat → β → m β
  | 0, b => pure b
  | n + 1, b => do
    match ← f () b with
    | .done b => pure b
    | .yield b => Turns.forIn f n b

instance {m : Type u → Type v} [Monad m] : ForIn m Turns Unit := ⟨fun t b f => Turns.forIn f t.n b⟩

def whileTurns : Turns := ⟨1 <<< 40⟩

/-- How deep a function that calls itself may go before the computation is `Abort.fuel`: honkic
writes such a function as a recursion on the depth left. -/
def callDepth : Nat := 1 <<< 16

end Honk

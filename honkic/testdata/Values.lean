import Accepted

/-! What functions of accepted.honk compute in Lean, beside what honki
computes: each is one whose order or width a wrong translation would
change. -/

open Honk

def is (r : M (I 64)) (v : Int) : Bool := match r with
  | .ok x => x.bv.toInt == v
  | .error _ => false

def ends {α : Type} (r : M α) (a : Abort) : Bool := match r with
  | .ok _ => false
  | .error e => e == a

def u (n : Nat) : U 8 := U.lit 8 n
def i (n : Int) : I 64 := I.lit 64 n
def four : Vector (I 64) 4 := #v[i 1, i 2, i 3, i 4]

-- the index is checked before the division
#guard ends (t.place_first four (i 9) (i 0)) .index
#guard ends (t.place_first four (i 2) (i 0)) .divide

-- at the operands' width, not the result's
#guard is (t.if_at_its_width true (u 255) (u 0)) 0
#guard is (t.if_at_its_width false (u 255) (u 7)) 8
#guard is (t.if_shifted true (u 255) (u 0)) 240
#guard is (t.not_of_an_if true (u 255) (u 0)) 0
#guard is (t.not_of_an_if false (u 255) (u 0)) 255
#guard is (t.added_to_a_sum (i 1000) true (u 255) (u 7)) 1006

#guard is (t.mixed true (u 200)) 200
#guard is (t.mixed false (u 200)) 30
#guard is (t.shadows (i 5)) 6
#guard match t.fib (i 10) (i 0) with
  | .ok (r, n) => r.bv.toInt == 55 && n.bv.toInt == 177
  | .error _ => false

-- a default is never a field, though one is named like it but for a `_`
#guard is (t.«exists» (i 3) (i 4)) 705072
#guard is (t.«initialize» t.«fun».«at») 1
#guard is (t.«initialize» t.«fun».«end») 2
#guard is (t.«generalizing» (i 3) (i 10) (i 20)) 33

-- names like those honkic makes, which have a ' instead of the _
#guard is (t.renamed (i 100) (i 1)) 102
#guard is (t.renamed (i 100) (i 0)) 0
#guard is (t.payload_beside (t.Shape.Round (i 3)) (i 7)) 115
#guard is (t.payload_beside t.Shape.Dot (i 7)) 0
#guard is (t.counts_rec (i 4)) 40

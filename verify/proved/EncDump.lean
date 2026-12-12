import Honk
import X64enc
/-!
What honkic's Lean of `x64::mov_rr` writes for every width and pair of
general registers, in the lines of verify/proved/enc_dump.honk, which prints
what the Honk writes: verify/proved/gate.sh compares the two.
-/
open Honk

def dumpLine (w : Nat) (t : x64.Ty) (d s : Nat) : String :=
  match x64.mov_rr {} t { n := I.lit 64 d } { n := I.lit 64 s } with
  | .ok c =>
    let v := (c.bytes.toList.zipIdx.map fun (b, i) => b.bv.toNat <<< (8 * i)).foldl (· + ·) 0
    s!"{w} {d} {s} {c.bytes.size} {v}"
  | .error _ => s!"{w} {d} {s} ends in a Check"

#eval do
  for (t, w) in [x64.Ty.I8, .I16, .I32, .I64].zipIdx do
    for d in [0:16] do
      for s in [0:16] do
        IO.println (dumpLine w t d s)

import Honk
import X64enc
/-!
What honkic's Lean of the encoders writes for each operand choice, in the
lines of verify/proved/enc_dump.honk, which prints what the Honk writes:
verify/proved/gate.sh compares the two.
-/
open Honk

def dumpLine (tag : String) (w a b k : Nat) (e : M x64.Code) : String :=
  match e with
  | .ok c =>
    let part (lo hi : Nat) := ((c.bytes.toList.zipIdx.filter fun (_, i) => lo ≤ i ∧ i < hi).map
      fun (x, i) => x.bv.toNat <<< (8 * (i - lo))).foldl (· + ·) 0
    s!"{tag} {w} {a} {b} {k} {c.bytes.size} {part 0 7} {part 7 15}"
  | .error _ => s!"{tag} {w} {a} {b} {k} ends in a Check"

def widths : List x64.Ty := [.I8, .I16, .I32, .I64]
def disps : List Int := [0, 1, -1, 127, -128, 128, -129, 2147483647, -2147483648]
def imms : List Int := [0, 1, -1, 127, 128, 255, 256, -128, -129, 32767, 65535, 65536, -32768, -32769, 2147483647,
  2147483648, 4294967295, 4294967296, -2147483648, -2147483649, 1311768467463790320, -1311768467463790320,
  9223372036854775807, -9223372036854775808]
def reg (i : Nat) : x64.Gpr := { n := I.lit 64 i }

#eval do
  for (t, w) in widths.zipIdx do
    for d in [0:16] do
      for s in [0:16] do
        IO.println (dumpLine "rr" w d s 0 (x64.mov_rr {} t (reg d) (reg s)))
  for (t, w) in widths.zipIdx do
    for r in [0:16] do
      for b in [0:16] do
        for (disp, k) in disps.zipIdx do
          let m := x64.Mem.Base (reg b) (I.lit 64 disp)
          IO.println (dumpLine "rm" w r b k (x64.mov_rm {} t (reg r) m))
          IO.println (dumpLine "mr" w r b k (x64.mov_mr {} t m (reg r)))
  for (op, o) in [x64.Alu.Add, .Or, .Adc, .Sbb, .And, .Sub, .Xor, .Cmp].zipIdx do
    for (t, w) in widths.zipIdx do
      for d in [0:16] do
        for s in [0:16] do
          IO.println (dumpLine "al" w d s o (x64.alu_rr {} op t (reg d) (reg s)))
  for (t, w) in widths.zipIdx do
    for d in [0:16] do
      for (v, k) in imms.zipIdx do
        IO.println (dumpLine "ri" w d 0 k (x64.mov_ri {} t (reg d) (I.lit 64 v)))

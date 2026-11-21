/-! Positive fixtures for honkc's kernel (honkc/kernel/README.md): one
declaration per kernel feature, all accepted by Lean's kernel. -/
universe u

namespace KFix

-- Structures: projections, structure eta, unit-like eta, Prop fields.
structure P where
  a : Nat
  b : Bool
theorem p_eta (x : P) : x = ⟨x.a, x.b⟩ := rfl
theorem p_proj : (P.mk 3 true).a = 3 := rfl
structure U where
theorem u_eq (x y : U) : x = y := rfl
structure PAnd (a b : Prop) : Prop where
  l : a
  r : b
theorem pand_l {a b : Prop} (h : PAnd a b) : a := h.l

-- Proof irrelevance, eta, let, beta.
theorem pirr (p : Prop) (h1 h2 : p) : h1 = h2 := rfl
theorem eta (f : Nat → Nat) : (fun x => f x) = f := rfl
def sq : Nat := let x := 5; x * x
theorem sq_eq : sq = 25 := rfl

-- Nat literals on big naturals (GMP in Lean's kernel).
theorem n_mul : Nat.mul 123456789012345678901234567890 98765432109876543210 = 12193263113702179522496570642237463801111263526900 := rfl
theorem n_sub : Nat.sub (Nat.pow 2 128) 1 = Nat.mul (Nat.sub (Nat.pow 2 64) 1) (Nat.add (Nat.pow 2 64) 1) := rfl
theorem n_pow : Nat.add (Nat.pow 2 128) 1 = 340282366920938463463374607431768211457 := rfl
theorem n_mod : Nat.mod 1000000007 97 = 41 := rfl
theorem n_div : Nat.div (Nat.pow 10 30) 7 = 142857142857142857142857142857 := rfl
theorem n_land : Nat.land 61680 65280 = 61440 := rfl
theorem n_lor : Nat.lor 61680 65280 = 65520 := rfl
theorem n_xor : Nat.xor 61680 65280 = 4080 := rfl
theorem n_shl : Nat.shiftLeft 5 70 = 5902958103587056517120 := rfl
theorem n_shr : Nat.shiftRight (Nat.pow 2 100) 37 = 9223372036854775808 := rfl
theorem n_gcd : Nat.gcd (Nat.pow 2 100) (Nat.pow 6 50) = 1125899906842624 := rfl
theorem n_beq : Nat.beq (Nat.pow 3 40) 12157665459056928801 = true := rfl
theorem n_ble : Nat.ble (Nat.pow 3 40) 12157665459056928801 = true := rfl
theorem n_succ : Nat.succ 99999999999999999999 = 100000000000000000000 := rfl

-- String literals.
theorem s_lit : "hé" = String.ofList ['h', 'é'] := rfl
theorem s_lit2 : String.ofList ['a'] = "a" := rfl

-- Quotients.
def qf : Quot (fun (a b : Nat) => a % 2 = b % 2) → Nat := Quot.lift (· % 2) (fun _ _ h => h)
theorem q_lift : qf (Quot.mk _ 5) = 1 := rfl
theorem q_ind (q : Quot (fun (a b : Nat) => a % 2 = b % 2)) : qf q < 2 :=
  Quot.ind (β := fun q => qf q < 2) (fun a => Nat.mod_lt a (by decide)) q

-- K-like reduction (Eq is a K-target).
theorem k_red (a : Nat) (h : a = a) : @Eq.rec Nat a (fun _ _ => Nat) 3 a h = 3 := rfl

-- Inductive types: indices, mutual, nested, reflexive.
inductive Vec (α : Type u) : Nat → Type u
  | nil : Vec α 0
  | cons {n : Nat} : α → Vec α n → Vec α (n + 1)
def Vec.len {α : Type u} : {n : Nat} → Vec α n → Nat
  | _, .nil => 0
  | _, .cons _ v => v.len + 1
theorem vec_len : (Vec.cons 1 (Vec.cons 2 Vec.nil)).len = 2 := rfl

mutual
inductive Even : Nat → Prop
  | zero : Even 0
  | succ {n : Nat} : Odd n → Even (n + 1)
inductive Odd : Nat → Prop
  | succ {n : Nat} : Even n → Odd (n + 1)
end
theorem even2 : Even 2 := .succ (.succ .zero)

inductive Tree where
  | node : List Tree → Tree
def Tree.size : Tree → Nat
  | .node ts => go ts + 1
where go : List Tree → Nat
  | [] => 0
  | t :: ts => t.size + go ts
theorem tree_size : (Tree.node [Tree.node [], Tree.node []]).size = 3 := rfl

inductive W where
  | sup : (Nat → W) → W
def W.depth : W → Nat
  | .sup f => (f 0).depth + 1

-- Large and Prop-only elimination; a universe-polymorphic definition.
theorem orElim (h : True ∨ False) : True := h.elim id False.elim
def idU {α : Sort u} (a : α) : α := a
theorem idU_eq : idU (idU 3) = 3 := rfl

end KFix

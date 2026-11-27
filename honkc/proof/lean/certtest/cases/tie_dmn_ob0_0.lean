-- division_modulo_negative_ok.honk ob0_0: tdiv, tmod, a product by a constant and a negation in P, against the prover's quotient and remainder atoms (HonkCert.tied)
def ob0_0_P (l0 : Int) : Prop :=
  ((((3 : Int) * (Int.tdiv l0 (3 : Int))) + (Int.tmod l0 (3 : Int))) = (- (7 : Int)))
theorem tie_dmn_ob0_0 (v_x_a0 : Int) (_h0 : (((0 : Int) + (1 : Int) * v_x_a0) = (-7 : Int))) :
    ob0_0_P ((0 : Int) + (1 : Int) * v_x_a0) :=
  HonkCert.tied [v_x_a0, (Int.tdiv ((0 : Int) + (1 : Int) * v_x_a0) (3 : Int)), (Int.tmod ((0 : Int) + (1 : Int) * v_x_a0) (3 : Int))]
    [.var, (.tdiv ⟨0, [(1, 0)]⟩ 3), (.tmod ⟨0, [(1, 0)]⟩ 3)]
    [(.rel .eq ⟨0, [(1, 0)]⟩ ⟨-7, []⟩)]
    [.div 1 2]
    (.rel .eq ⟨0, [(3, 1), (1, 2)]⟩ ⟨-7, []⟩)
    (.gEq (.fm true [(0, 0), (1, 1), (2, 0)] [(0, 1, 1, 1), (3, 2, 1, 1)]) (.fm true [(0, 1), (1, 0), (2, 0)] [(1, 0, 1, 1), (2, 3, 1, 1)]))
    [⟨0, [(1, 0)]⟩] [] []
    (.rel .eq (.add (.mul (.lit 3) (.tdiv (.leaf 0) (.lit 3))) (.tmod (.leaf 0) (.lit 3))) (.neg (.lit 7)))
    (by decide +kernel)
    ⟨rfl, rfl, rfl, trivial⟩ trivial ⟨_h0, trivial⟩ trivial

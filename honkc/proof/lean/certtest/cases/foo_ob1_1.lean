-- build/xcheck/floor_opaque_terms_ok.ok.lean ob1_1 (raw): disjunction and disequality hypotheses, goal decided by its constants
theorem foo_ob1_1_cert (v_x_a10 : Int) (atom_14_a14 : Int) (atom_15_a15 : Int) (_h0 : (((((0 : Int) + (1 : Int) * v_x_a10) < (10 : Int)) ∧ (((0 : Int) + (1 : Int) * atom_14_a14) = (1 : Int))) ∨ ((¬ (((0 : Int) + (1 : Int) * v_x_a10) < (10 : Int))) ∧ (((0 : Int) + (1 : Int) * atom_14_a14) = (0 : Int))))) (_h1 : (((((0 : Int) + (1 : Int) * v_x_a10) < (10 : Int)) ∧ (((0 : Int) + (1 : Int) * atom_15_a15) = (1 : Int))) ∨ ((¬ (((0 : Int) + (1 : Int) * v_x_a10) < (10 : Int))) ∧ (((0 : Int) + (1 : Int) * atom_15_a15) = (0 : Int))))) (_h2 : (((0 : Int) + (1 : Int) * atom_15_a15) ≠ (0 : Int))) :
    ((1 : Int) ≠ (0 : Int)) :=
  HonkCert.sound [v_x_a10, atom_14_a14, atom_15_a15]
    [.var, .var, .var]
    [(.or (.and (.rel .lt ⟨0, [(1, 0)]⟩ ⟨10, []⟩) (.rel .eq ⟨0, [(1, 1)]⟩ ⟨1, []⟩)) (.and (.not (.rel .lt ⟨0, [(1, 0)]⟩ ⟨10, []⟩)) (.rel .eq ⟨0, [(1, 1)]⟩ ⟨0, []⟩))), (.or (.and (.rel .lt ⟨0, [(1, 0)]⟩ ⟨10, []⟩) (.rel .eq ⟨0, [(1, 2)]⟩ ⟨1, []⟩)) (.and (.not (.rel .lt ⟨0, [(1, 0)]⟩ ⟨10, []⟩)) (.rel .eq ⟨0, [(1, 2)]⟩ ⟨0, []⟩))), (.rel .ne ⟨0, [(1, 2)]⟩ ⟨0, []⟩)]
    []
    (.rel .ne ⟨1, []⟩ ⟨0, []⟩)
    .triv
    (by decide +kernel) ⟨rfl, rfl, rfl, trivial⟩ trivial ⟨_h0, _h1, _h2, trivial⟩

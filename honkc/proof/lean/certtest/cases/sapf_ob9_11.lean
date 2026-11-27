-- build/xcheck/spec_and_proof_fn.ok.lean ob9_11 (raw): a conjunction goal
theorem sapf_ob9_11_cert (v_n_a0 : Int) (atom_6_a6 : Int) (atom_7_a7 : Int) (_h0 : (((0 : Int) + (1 : Int) * v_n_a0) ≥ (0 : Int))) (_h1 : (((0 : Int) + (1 : Int) * atom_6_a6) ≥ (1 : Int))) (_h2 : (((0 : Int) + (1 : Int) * atom_6_a6) < ((1 : Int) + (1 : Int) * v_n_a0))) (_h3 : (((0 : Int) + (1 : Int) * atom_7_a7) ≥ (0 : Int))) :
    ((((0 : Int) + (1 : Int) * v_n_a0 + (-1 : Int) * atom_6_a6) ≥ (0 : Int)) ∧ (((0 : Int) + (1 : Int) * v_n_a0 + (-1 : Int) * atom_6_a6) < ((1 : Int) + (1 : Int) * v_n_a0 + (-1 : Int) * atom_6_a6))) :=
  HonkCert.sound [v_n_a0, atom_6_a6, atom_7_a7]
    [.var, .var, .var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.rel .ge ⟨0, [(1, 1)]⟩ ⟨1, []⟩), (.rel .lt ⟨0, [(1, 1)]⟩ ⟨1, [(1, 0)]⟩), (.rel .ge ⟨0, [(1, 2)]⟩ ⟨0, []⟩)]
    []
    (.and (.rel .ge ⟨0, [(1, 0), (-1, 1)]⟩ ⟨0, []⟩) (.rel .lt ⟨0, [(1, 0), (-1, 1)]⟩ ⟨1, [(1, 0), (-1, 1)]⟩))
    (.gAnd (.fm true [(2, 0), (4, 0)] [(1, 0, 1, 1)]) .triv)
    (by decide +kernel) ⟨rfl, rfl, rfl, trivial⟩ trivial ⟨_h0, _h1, _h2, _h3, trivial⟩

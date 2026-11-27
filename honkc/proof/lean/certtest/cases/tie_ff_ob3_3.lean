-- floor_facts_ok.honk ob3_3: a measure at a call (0 ≤ D ∧ D < prev) (HonkCert.tied)
def ob3_3_P (l0 : Int) (l1 : Int) : Prop :=
  (((0 : Int) ≤ l0) ∧ (l0 < l1))
theorem tie_ff_ob3_3 (v_i_a0 : Int) (v_n_a1 : Int) (_h0 : (((0 : Int) + (1 : Int) * v_i_a0) ≥ (0 : Int))) (_h1 : (((0 : Int) + (1 : Int) * v_i_a0) < ((5 : Int) + (1 : Int) * v_n_a1))) :
    ob3_3_P ((0 : Int) + (1 : Int) * v_i_a0) ((5 : Int) + (1 : Int) * v_n_a1) :=
  HonkCert.tied [v_i_a0, v_n_a1]
    [.var, .var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.rel .lt ⟨0, [(1, 0)]⟩ ⟨5, [(1, 1)]⟩)]
    []
    (.and (.rel .le ⟨0, []⟩ ⟨0, [(1, 0)]⟩) (.rel .lt ⟨0, [(1, 0)]⟩ ⟨5, [(1, 1)]⟩))
    (.gAnd (.fm true [(0, 0), (2, 0)] [(1, 0, 1, 1)]) (.fm true [(1, 0), (2, 0)] [(0, 1, 1, 1)]))
    [⟨0, [(1, 0)]⟩, ⟨5, [(1, 1)]⟩] [] []
    (.and (.rel .le (.lit 0) (.leaf 0)) (.rel .lt (.leaf 0) (.leaf 1)))
    (by decide +kernel)
    ⟨rfl, rfl, trivial⟩ trivial ⟨_h0, _h1, trivial⟩ trivial

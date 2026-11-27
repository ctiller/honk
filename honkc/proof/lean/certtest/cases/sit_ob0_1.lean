-- build/xcheck/spec_int_types_ok.ok.lean ob0_1 (raw): a negated equality hypothesis split as < / >, a disjunction goal
theorem sit_ob0_1_cert (v_n_a0 : Int) (_h0 : (((0 : Int) + (1 : Int) * v_n_a0) ≥ (0 : Int))) (_h1 : (¬ (((0 : Int) + (1 : Int) * v_n_a0) = (0 : Int)))) :
    (((((-1 : Int) + (1 : Int) * v_n_a0) ≥ (0 : Int)) ∨ (((-1 : Int) + (1 : Int) * v_n_a0) ≥ (0 : Int))) ∨ (((0 : Int) + (1 : Int) * v_n_a0) ≥ (1 : Int))) :=
  HonkCert.sound [v_n_a0]
    [.var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.not (.rel .eq ⟨0, [(1, 0)]⟩ ⟨0, []⟩))]
    []
    (.or (.or (.rel .ge ⟨-1, [(1, 0)]⟩ ⟨0, []⟩) (.rel .ge ⟨-1, [(1, 0)]⟩ ⟨0, []⟩)) (.rel .ge ⟨0, [(1, 0)]⟩ ⟨1, []⟩))
    (.gOrL (.gOrL (.hNe 1 (.fm false [(0, 0), (1, 0)] [(1, 0, 1, 1)]) (.fm true [(1, 0), (2, 0)] [(1, 0, 1, 1)]))))
    (by decide +kernel) ⟨rfl, trivial⟩ trivial ⟨_h0, _h1, trivial⟩

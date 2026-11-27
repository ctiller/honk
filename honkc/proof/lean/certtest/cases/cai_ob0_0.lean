-- build/xcheck/contracts_and_invariants.ok.lean ob0_0 (raw): a conjunction hypothesis, FM with the goal
theorem cai_ob0_0_cert (v_delta_a1 : Int) (v_x_a0 : Int) (_h0 : (((0 : Int) + (1 : Int) * v_delta_a1) ≥ (0 : Int))) (_h1 : ((((0 : Int) + (1 : Int) * v_x_a0) ≤ (1000 : Int)) ∧ (((0 : Int) + (1 : Int) * v_delta_a1) ≤ (1000 : Int)))) :
    (((0 : Int) + (1 : Int) * v_x_a0 + (1 : Int) * v_delta_a1) ≤ (2000 : Int)) :=
  HonkCert.sound [v_delta_a1, v_x_a0]
    [.var, .var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.and (.rel .le ⟨0, [(1, 1)]⟩ ⟨1000, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨1000, []⟩))]
    []
    (.rel .le ⟨0, [(1, 1), (1, 0)]⟩ ⟨2000, []⟩)
    (.fm true [(1, 0), (1, 1), (2, 0)] [(1, 2, 1, 1), (0, 3, 1, 1)])
    (by decide +kernel) ⟨rfl, rfl, trivial⟩ trivial ⟨_h0, _h1, trivial⟩

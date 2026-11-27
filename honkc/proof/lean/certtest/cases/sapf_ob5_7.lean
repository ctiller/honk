-- build/xcheck/spec_and_proof_fn.ok.lean ob5_7 (raw): a disjunction hypothesis with a negated relation
theorem sapf_ob5_7_cert (v_n_a0 : Int) (call_fn0_a3_a3 : Int) (_h0 : (((0 : Int) + (1 : Int) * v_n_a0) ≥ (0 : Int))) (_h1 : ((¬ (((0 : Int) + (1 : Int) * v_n_a0) > (0 : Int))) ∨ (((0 : Int) + (1 : Int) * call_fn0_a3_a3) ≥ (0 : Int)))) :
    (((0 : Int) + (1 : Int) * v_n_a0) ≥ (0 : Int)) :=
  HonkCert.sound [v_n_a0, call_fn0_a3_a3]
    [.var, .var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.or (.not (.rel .gt ⟨0, [(1, 0)]⟩ ⟨0, []⟩)) (.rel .ge ⟨0, [(1, 1)]⟩ ⟨0, []⟩))]
    []
    (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩)
    (.fm true [(0, 0), (2, 0)] [(1, 0, 1, 1)])
    (by decide +kernel) ⟨rfl, rfl, trivial⟩ trivial ⟨_h0, _h1, trivial⟩

-- build/xcheck/refinement_and_tracked.ok.lean ob3_3 (raw): a disequality goal under a disequality hypothesis
theorem rat_ob3_3_cert (atom_1_a1 : Int) (_h0 : (((0 : Int) + (1 : Int) * atom_1_a1) ≠ (0 : Int))) :
    ((¬ True) ∨ (((0 : Int) + (1 : Int) * atom_1_a1) ≠ (0 : Int))) :=
  HonkCert.sound [atom_1_a1]
    [.var]
    [(.rel .ne ⟨0, [(1, 0)]⟩ ⟨0, []⟩)]
    []
    (.or (.not .tt) (.rel .ne ⟨0, [(1, 0)]⟩ ⟨0, []⟩))
    (.gOrR (.hNe 0 (.gNeLt (.fm true [(0, 0), (1, 0)] [(0, 1, 1, 1)])) (.gNeGt (.fm true [(0, 0), (1, 0)] [(1, 0, 1, 1)]))))
    (by decide +kernel) ⟨rfl, trivial⟩ trivial ⟨_h0, trivial⟩

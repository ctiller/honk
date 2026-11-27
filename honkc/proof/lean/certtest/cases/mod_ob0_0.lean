-- certtest/src/mod_ok.honk ob0_0 (build/honkc.new): Int.tmod with a possibly negative dividend; goal is the prover goal (build/honkc ob_0)
theorem mod_ob0_0_cert (v_x_a0 : Int) (_h0 : ((((0 : Int) + (1 : Int) * v_x_a0) ≥ (-50 : Int)) ∧ (((0 : Int) + (1 : Int) * v_x_a0) ≤ (100 : Int)))) :
    ((((0 : Int) + (1 : Int) * (Int.tmod ((0 : Int) + (1 : Int) * v_x_a0) (3 : Int))) > (-3 : Int)) ∧ (((0 : Int) + (1 : Int) * (Int.tmod ((0 : Int) + (1 : Int) * v_x_a0) (3 : Int))) < (3 : Int))) :=
  HonkCert.sound [v_x_a0, (Int.tmod ((0 : Int) + (1 : Int) * v_x_a0) (3 : Int)), (Int.tdiv ((0 : Int) + (1 : Int) * v_x_a0) (3 : Int))]
    [.var, (.tmod ⟨0, [(1, 0)]⟩ 3), (.tdiv ⟨0, [(1, 0)]⟩ 3)]
    [(.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨-50, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩))]
    [.div 2 1]
    (.and (.rel .gt ⟨0, [(1, 1)]⟩ ⟨-3, []⟩) (.rel .lt ⟨0, [(1, 1)]⟩ ⟨3, []⟩))
    (.gAnd (.hAnd 0 (.hAnd 1 (.hOr 3 (.fm true [(3, 1), (4, 0)] [(1, 0, 1, 1)]) (.fm true [(3, 1), (4, 0)] [(1, 0, 1, 1)])))) (.hAnd 0 (.hAnd 1 (.hOr 3 (.fm true [(3, 2), (4, 0)] [(0, 1, 1, 1)]) (.fm true [(3, 2), (4, 0)] [(0, 1, 1, 1)])))))
    (by decide +kernel) ⟨rfl, rfl, rfl, trivial⟩ trivial ⟨_h0, trivial⟩

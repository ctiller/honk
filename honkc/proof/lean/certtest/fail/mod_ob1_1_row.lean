-- MUST FAIL: mod_ob1_1_cert with an FM step reading the wrong row (or the last input one row off)
theorem mod_ob1_1_wrong_row (v_x_a0 : Int) (v_y_a4 : Int) (_h0 : (((((0 : Int) + (1 : Int) * v_x_a0) ≥ (0 : Int)) ∧ (((0 : Int) + (1 : Int) * v_x_a0) ≤ (100 : Int))) ∧ (((0 : Int) + (1 : Int) * v_y_a4) ≠ ((0 : Int) + (1 : Int) * v_x_a0)))) :
    (((0 : Int) + (1 : Int) * (Int.tdiv ((0 : Int) + (1 : Int) * v_x_a0) (2 : Int))) ≤ (50 : Int)) :=
  HonkCert.sound [v_x_a0, v_y_a4, (Int.tdiv ((0 : Int) + (1 : Int) * v_x_a0) (2 : Int)), (Int.tmod ((0 : Int) + (1 : Int) * v_x_a0) (2 : Int))]
    [.var, .var, (.tdiv ⟨0, [(1, 0)]⟩ 2), (.tmod ⟨0, [(1, 0)]⟩ 2)]
    [(.and (.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩)) (.rel .ne ⟨0, [(1, 1)]⟩ ⟨0, [(1, 0)]⟩))]
    [.div 2 3]
    (.rel .le ⟨0, [(1, 2)]⟩ ⟨50, []⟩)
    (.hAnd 0 (.hAnd 0 (.hAnd 1 (.hNe 2 (.hOr 4 (.fm true [(1, 1), (3, 0), (4, 1), (5, 0)] [(0, 0, 1, 1), (4, 3, 1, 2), (5, 2, 1, 1)]) (.fm false [(0, 0), (4, 0)] [(1, 0, 1, 1)])) (.hOr 4 (.fm true [(1, 1), (3, 0), (4, 1), (5, 0)] [(1, 0, 1, 1), (4, 3, 1, 2), (5, 2, 1, 1)]) (.fm false [(0, 0), (4, 0)] [(1, 0, 1, 1)]))))))
    (by decide +kernel) ⟨rfl, rfl, rfl, rfl, trivial⟩ trivial ⟨_h0, trivial⟩

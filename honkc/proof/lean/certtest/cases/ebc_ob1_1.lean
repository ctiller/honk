-- build/xcheck/expr_by_and_calc.ok.lean ob1_1 (raw): length fact, a constant disequality, Int.tdiv with its division fact
theorem ebc_ob1_1_cert (len_xs_a1 : Int) (v_lo_a2 : Int) (v_hi_a3 : Int) (_len0 : (0 ≤ len_xs_a1)) (_h0 : (((0 : Int) + (1 : Int) * len_xs_a1) ≥ (0 : Int))) (_h1 : ((((0 : Int) ≤ ((0 : Int) + (1 : Int) * v_lo_a2)) ∧ (((0 : Int) + (1 : Int) * v_lo_a2) < ((0 : Int) + (1 : Int) * v_hi_a3))) ∧ (((0 : Int) + (1 : Int) * v_hi_a3) ≤ ((0 : Int) + (1 : Int) * len_xs_a1)))) (_h2 : ((2 : Int) ≠ (0 : Int))) (_h3 : (((0 : Int) + (1 : Int) * v_hi_a3) > ((0 : Int) + (1 : Int) * v_lo_a2))) :
    (((0 : Int) + (1 : Int) * v_lo_a2) ≤ ((0 : Int) + (1 : Int) * v_lo_a2 + (1 : Int) * (Int.tdiv ((0 : Int) + (1 : Int) * v_hi_a3 + (-1 : Int) * v_lo_a2) (2 : Int)))) :=
  HonkCert.sound [len_xs_a1, v_lo_a2, v_hi_a3, (Int.tdiv ((0 : Int) + (1 : Int) * v_hi_a3 + (-1 : Int) * v_lo_a2) (2 : Int)), (Int.tmod ((0 : Int) + (1 : Int) * v_hi_a3 + (-1 : Int) * v_lo_a2) (2 : Int))]
    [.var, .var, .var, (.tdiv ⟨0, [(1, 2), (-1, 1)]⟩ 2), (.tmod ⟨0, [(1, 2), (-1, 1)]⟩ 2)]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.and (.and (.rel .le ⟨0, []⟩ ⟨0, [(1, 1)]⟩) (.rel .lt ⟨0, [(1, 1)]⟩ ⟨0, [(1, 2)]⟩)) (.rel .le ⟨0, [(1, 2)]⟩ ⟨0, [(1, 0)]⟩)), (.rel .ne ⟨2, []⟩ ⟨0, []⟩), (.rel .gt ⟨0, [(1, 2)]⟩ ⟨0, [(1, 1)]⟩)]
    [.len 0, .div 3 4]
    (.rel .le ⟨0, [(1, 1)]⟩ ⟨0, [(1, 1), (1, 3)]⟩)
    (.hAnd 1 (.hAnd 1 (.hNe 2 (.fm false [(2, 0)] []) (.hAnd 5 (.hOr 8 (.fm true [(3, 0), (5, 0), (8, 2), (9, 0)] [(0, 1, 1, 1), (3, 4, 2, 1), (2, 5, 1, 1)]) (.fm false [(3, 0), (8, 0)] [(0, 1, 1, 1)]))))))
    (by decide +kernel) ⟨rfl, rfl, rfl, rfl, rfl, trivial⟩ ⟨_len0, trivial⟩ ⟨_h0, _h1, _h2, _h3, trivial⟩

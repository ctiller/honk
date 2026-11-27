-- Wrong certificates for mod_ob1_1_cert (cases/mod_ob1_1.lean): the checker returns false.
-- the last FM step multiplier one too large
example : HonkCert.checkRoot [.var, .var, (.tdiv ⟨0, [(1, 0)]⟩ 2), (.tmod ⟨0, [(1, 0)]⟩ 2)]
    [(.and (.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩)) (.rel .ne ⟨0, [(1, 1)]⟩ ⟨0, [(1, 0)]⟩))]
    [.div 2 3]
    (.rel .le ⟨0, [(1, 2)]⟩ ⟨50, []⟩)
    (.hAnd 0 (.hAnd 0 (.hAnd 1 (.hNe 2 (.hOr 4 (.fm true [(1, 1), (3, 0), (4, 1), (5, 0)] [(1, 0, 1, 1), (4, 3, 1, 2), (5, 2, 2, 1)]) (.fm false [(0, 0), (4, 0)] [(1, 0, 1, 1)])) (.hOr 4 (.fm true [(1, 1), (3, 0), (4, 1), (5, 0)] [(1, 0, 1, 1), (4, 3, 1, 2), (5, 2, 1, 1)]) (.fm false [(0, 0), (4, 0)] [(1, 0, 1, 1)])))))) = false := by decide +kernel
-- an FM step reading the wrong row (or the last input one row off)
example : HonkCert.checkRoot [.var, .var, (.tdiv ⟨0, [(1, 0)]⟩ 2), (.tmod ⟨0, [(1, 0)]⟩ 2)]
    [(.and (.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩)) (.rel .ne ⟨0, [(1, 1)]⟩ ⟨0, [(1, 0)]⟩))]
    [.div 2 3]
    (.rel .le ⟨0, [(1, 2)]⟩ ⟨50, []⟩)
    (.hAnd 0 (.hAnd 0 (.hAnd 1 (.hNe 2 (.hOr 4 (.fm true [(1, 1), (3, 0), (4, 1), (5, 0)] [(0, 0, 1, 1), (4, 3, 1, 2), (5, 2, 1, 1)]) (.fm false [(0, 0), (4, 0)] [(1, 0, 1, 1)])) (.hOr 4 (.fm true [(1, 1), (3, 0), (4, 1), (5, 0)] [(1, 0, 1, 1), (4, 3, 1, 2), (5, 2, 1, 1)]) (.fm false [(0, 0), (4, 0)] [(1, 0, 1, 1)])))))) = false := by decide +kernel
-- the first split pointing at the next hypothesis
example : HonkCert.checkRoot [.var, .var, (.tdiv ⟨0, [(1, 0)]⟩ 2), (.tmod ⟨0, [(1, 0)]⟩ 2)]
    [(.and (.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩)) (.rel .ne ⟨0, [(1, 1)]⟩ ⟨0, [(1, 0)]⟩))]
    [.div 2 3]
    (.rel .le ⟨0, [(1, 2)]⟩ ⟨50, []⟩)
    (.hAnd 1 (.hAnd 0 (.hAnd 1 (.hNe 2 (.hOr 4 (.fm true [(1, 1), (3, 0), (4, 1), (5, 0)] [(1, 0, 1, 1), (4, 3, 1, 2), (5, 2, 1, 1)]) (.fm false [(0, 0), (4, 0)] [(1, 0, 1, 1)])) (.hOr 4 (.fm true [(1, 1), (3, 0), (4, 1), (5, 0)] [(1, 0, 1, 1), (4, 3, 1, 2), (5, 2, 1, 1)]) (.fm false [(0, 0), (4, 0)] [(1, 0, 1, 1)])))))) = false := by decide +kernel

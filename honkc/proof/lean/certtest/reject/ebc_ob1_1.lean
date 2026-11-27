-- Wrong certificates for ebc_ob1_1_cert (cases/ebc_ob1_1.lean): the checker returns false.
-- the last FM step multiplier one too large
example : HonkCert.checkRoot [.var, .var, .var, (.tdiv ⟨0, [(1, 2), (-1, 1)]⟩ 2), (.tmod ⟨0, [(1, 2), (-1, 1)]⟩ 2)]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.and (.and (.rel .le ⟨0, []⟩ ⟨0, [(1, 1)]⟩) (.rel .lt ⟨0, [(1, 1)]⟩ ⟨0, [(1, 2)]⟩)) (.rel .le ⟨0, [(1, 2)]⟩ ⟨0, [(1, 0)]⟩)), (.rel .ne ⟨2, []⟩ ⟨0, []⟩), (.rel .gt ⟨0, [(1, 2)]⟩ ⟨0, [(1, 1)]⟩)]
    [.len 0, .div 3 4]
    (.rel .le ⟨0, [(1, 1)]⟩ ⟨0, [(1, 1), (1, 3)]⟩)
    (.hAnd 1 (.hAnd 1 (.hNe 2 (.fm false [(2, 0)] []) (.hAnd 5 (.hOr 8 (.fm true [(3, 0), (5, 0), (8, 2), (9, 0)] [(0, 1, 1, 1), (3, 4, 2, 1), (2, 5, 2, 1)]) (.fm false [(3, 0), (8, 0)] [(0, 1, 1, 1)])))))) = false := by decide +kernel
-- an FM step reading the wrong row (or the last input one row off)
example : HonkCert.checkRoot [.var, .var, .var, (.tdiv ⟨0, [(1, 2), (-1, 1)]⟩ 2), (.tmod ⟨0, [(1, 2), (-1, 1)]⟩ 2)]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.and (.and (.rel .le ⟨0, []⟩ ⟨0, [(1, 1)]⟩) (.rel .lt ⟨0, [(1, 1)]⟩ ⟨0, [(1, 2)]⟩)) (.rel .le ⟨0, [(1, 2)]⟩ ⟨0, [(1, 0)]⟩)), (.rel .ne ⟨2, []⟩ ⟨0, []⟩), (.rel .gt ⟨0, [(1, 2)]⟩ ⟨0, [(1, 1)]⟩)]
    [.len 0, .div 3 4]
    (.rel .le ⟨0, [(1, 1)]⟩ ⟨0, [(1, 1), (1, 3)]⟩)
    (.hAnd 1 (.hAnd 1 (.hNe 2 (.fm false [(2, 1)] []) (.hAnd 5 (.hOr 8 (.fm true [(3, 0), (5, 0), (8, 2), (9, 0)] [(0, 1, 1, 1), (3, 4, 2, 1), (2, 5, 1, 1)]) (.fm false [(3, 0), (8, 0)] [(0, 1, 1, 1)])))))) = false := by decide +kernel
-- the first split pointing at the next hypothesis
example : HonkCert.checkRoot [.var, .var, .var, (.tdiv ⟨0, [(1, 2), (-1, 1)]⟩ 2), (.tmod ⟨0, [(1, 2), (-1, 1)]⟩ 2)]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.and (.and (.rel .le ⟨0, []⟩ ⟨0, [(1, 1)]⟩) (.rel .lt ⟨0, [(1, 1)]⟩ ⟨0, [(1, 2)]⟩)) (.rel .le ⟨0, [(1, 2)]⟩ ⟨0, [(1, 0)]⟩)), (.rel .ne ⟨2, []⟩ ⟨0, []⟩), (.rel .gt ⟨0, [(1, 2)]⟩ ⟨0, [(1, 1)]⟩)]
    [.len 0, .div 3 4]
    (.rel .le ⟨0, [(1, 1)]⟩ ⟨0, [(1, 1), (1, 3)]⟩)
    (.hAnd 2 (.hAnd 1 (.hNe 2 (.fm false [(2, 0)] []) (.hAnd 5 (.hOr 8 (.fm true [(3, 0), (5, 0), (8, 2), (9, 0)] [(0, 1, 1, 1), (3, 4, 2, 1), (2, 5, 1, 1)]) (.fm false [(3, 0), (8, 0)] [(0, 1, 1, 1)])))))) = false := by decide +kernel

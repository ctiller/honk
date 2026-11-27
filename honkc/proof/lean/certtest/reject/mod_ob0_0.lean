-- Wrong certificates for mod_ob0_0_cert (cases/mod_ob0_0.lean): the checker returns false.
-- the last FM step multiplier one too large
example : HonkCert.checkRoot [.var, (.tmod ⟨0, [(1, 0)]⟩ 3), (.tdiv ⟨0, [(1, 0)]⟩ 3)]
    [(.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨-50, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩))]
    [.div 2 1]
    (.and (.rel .gt ⟨0, [(1, 1)]⟩ ⟨-3, []⟩) (.rel .lt ⟨0, [(1, 1)]⟩ ⟨3, []⟩))
    (.gAnd (.hAnd 0 (.hAnd 1 (.hOr 3 (.fm true [(3, 1), (4, 0)] [(1, 0, 2, 1)]) (.fm true [(3, 1), (4, 0)] [(1, 0, 1, 1)])))) (.hAnd 0 (.hAnd 1 (.hOr 3 (.fm true [(3, 2), (4, 0)] [(0, 1, 1, 1)]) (.fm true [(3, 2), (4, 0)] [(0, 1, 1, 1)]))))) = false := by decide +kernel
-- an FM step reading the wrong row (or the last input one row off)
example : HonkCert.checkRoot [.var, (.tmod ⟨0, [(1, 0)]⟩ 3), (.tdiv ⟨0, [(1, 0)]⟩ 3)]
    [(.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨-50, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩))]
    [.div 2 1]
    (.and (.rel .gt ⟨0, [(1, 1)]⟩ ⟨-3, []⟩) (.rel .lt ⟨0, [(1, 1)]⟩ ⟨3, []⟩))
    (.gAnd (.hAnd 0 (.hAnd 1 (.hOr 3 (.fm true [(3, 1), (4, 0)] [(0, 0, 1, 1)]) (.fm true [(3, 1), (4, 0)] [(1, 0, 1, 1)])))) (.hAnd 0 (.hAnd 1 (.hOr 3 (.fm true [(3, 2), (4, 0)] [(0, 1, 1, 1)]) (.fm true [(3, 2), (4, 0)] [(0, 1, 1, 1)]))))) = false := by decide +kernel
-- the first split pointing at the next hypothesis
example : HonkCert.checkRoot [.var, (.tmod ⟨0, [(1, 0)]⟩ 3), (.tdiv ⟨0, [(1, 0)]⟩ 3)]
    [(.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨-50, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩))]
    [.div 2 1]
    (.and (.rel .gt ⟨0, [(1, 1)]⟩ ⟨-3, []⟩) (.rel .lt ⟨0, [(1, 1)]⟩ ⟨3, []⟩))
    (.gAnd (.hAnd 1 (.hAnd 1 (.hOr 3 (.fm true [(3, 1), (4, 0)] [(1, 0, 1, 1)]) (.fm true [(3, 1), (4, 0)] [(1, 0, 1, 1)])))) (.hAnd 0 (.hAnd 1 (.hOr 3 (.fm true [(3, 2), (4, 0)] [(0, 1, 1, 1)]) (.fm true [(3, 2), (4, 0)] [(0, 1, 1, 1)]))))) = false := by decide +kernel

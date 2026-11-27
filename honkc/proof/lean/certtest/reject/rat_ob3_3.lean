-- Wrong certificates for rat_ob3_3_cert (cases/rat_ob3_3.lean): the checker returns false.
-- the last FM step multiplier one too large
example : HonkCert.checkRoot [.var]
    [(.rel .ne ⟨0, [(1, 0)]⟩ ⟨0, []⟩)]
    []
    (.or (.not .tt) (.rel .ne ⟨0, [(1, 0)]⟩ ⟨0, []⟩))
    (.gOrR (.hNe 0 (.gNeLt (.fm true [(0, 0), (1, 0)] [(0, 1, 2, 1)])) (.gNeGt (.fm true [(0, 0), (1, 0)] [(1, 0, 1, 1)])))) = false := by decide +kernel
-- an FM step reading the wrong row (or the last input one row off)
example : HonkCert.checkRoot [.var]
    [(.rel .ne ⟨0, [(1, 0)]⟩ ⟨0, []⟩)]
    []
    (.or (.not .tt) (.rel .ne ⟨0, [(1, 0)]⟩ ⟨0, []⟩))
    (.gOrR (.hNe 0 (.gNeLt (.fm true [(0, 0), (1, 0)] [(1, 1, 1, 1)])) (.gNeGt (.fm true [(0, 0), (1, 0)] [(1, 0, 1, 1)])))) = false := by decide +kernel
-- the first split pointing at the next hypothesis
example : HonkCert.checkRoot [.var]
    [(.rel .ne ⟨0, [(1, 0)]⟩ ⟨0, []⟩)]
    []
    (.or (.not .tt) (.rel .ne ⟨0, [(1, 0)]⟩ ⟨0, []⟩))
    (.gOrR (.hNe 1 (.gNeLt (.fm true [(0, 0), (1, 0)] [(0, 1, 1, 1)])) (.gNeGt (.fm true [(0, 0), (1, 0)] [(1, 0, 1, 1)])))) = false := by decide +kernel

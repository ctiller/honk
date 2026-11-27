-- Wrong certificates for sapf_ob5_7_cert (cases/sapf_ob5_7.lean): the checker returns false.
-- the last FM step multiplier one too large
example : HonkCert.checkRoot [.var, .var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.or (.not (.rel .gt ⟨0, [(1, 0)]⟩ ⟨0, []⟩)) (.rel .ge ⟨0, [(1, 1)]⟩ ⟨0, []⟩))]
    []
    (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩)
    (.fm true [(0, 0), (2, 0)] [(1, 0, 2, 1)]) = false := by decide +kernel
-- an FM step reading the wrong row (or the last input one row off)
example : HonkCert.checkRoot [.var, .var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.or (.not (.rel .gt ⟨0, [(1, 0)]⟩ ⟨0, []⟩)) (.rel .ge ⟨0, [(1, 1)]⟩ ⟨0, []⟩))]
    []
    (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩)
    (.fm true [(0, 0), (2, 0)] [(0, 0, 1, 1)]) = false := by decide +kernel

-- Wrong certificates for cai_ob0_0_cert (cases/cai_ob0_0.lean): the checker returns false.
-- the last FM step multiplier one too large
example : HonkCert.checkRoot [.var, .var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.and (.rel .le ⟨0, [(1, 1)]⟩ ⟨1000, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨1000, []⟩))]
    []
    (.rel .le ⟨0, [(1, 1), (1, 0)]⟩ ⟨2000, []⟩)
    (.fm true [(1, 0), (1, 1), (2, 0)] [(1, 2, 1, 1), (0, 3, 2, 1)]) = false := by decide +kernel
-- an FM step reading the wrong row (or the last input one row off)
example : HonkCert.checkRoot [.var, .var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.and (.rel .le ⟨0, [(1, 1)]⟩ ⟨1000, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨1000, []⟩))]
    []
    (.rel .le ⟨0, [(1, 1), (1, 0)]⟩ ⟨2000, []⟩)
    (.fm true [(1, 0), (1, 1), (2, 0)] [(2, 2, 1, 1), (0, 3, 1, 1)]) = false := by decide +kernel

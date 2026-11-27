-- Wrong certificates for sapf_ob9_11_cert (cases/sapf_ob9_11.lean): the checker returns false.
-- the last FM step multiplier one too large
example : HonkCert.checkRoot [.var, .var, .var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.rel .ge ⟨0, [(1, 1)]⟩ ⟨1, []⟩), (.rel .lt ⟨0, [(1, 1)]⟩ ⟨1, [(1, 0)]⟩), (.rel .ge ⟨0, [(1, 2)]⟩ ⟨0, []⟩)]
    []
    (.and (.rel .ge ⟨0, [(1, 0), (-1, 1)]⟩ ⟨0, []⟩) (.rel .lt ⟨0, [(1, 0), (-1, 1)]⟩ ⟨1, [(1, 0), (-1, 1)]⟩))
    (.gAnd (.fm true [(2, 0), (4, 0)] [(1, 0, 2, 1)]) .triv) = false := by decide +kernel
-- an FM step reading the wrong row (or the last input one row off)
example : HonkCert.checkRoot [.var, .var, .var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.rel .ge ⟨0, [(1, 1)]⟩ ⟨1, []⟩), (.rel .lt ⟨0, [(1, 1)]⟩ ⟨1, [(1, 0)]⟩), (.rel .ge ⟨0, [(1, 2)]⟩ ⟨0, []⟩)]
    []
    (.and (.rel .ge ⟨0, [(1, 0), (-1, 1)]⟩ ⟨0, []⟩) (.rel .lt ⟨0, [(1, 0), (-1, 1)]⟩ ⟨1, [(1, 0), (-1, 1)]⟩))
    (.gAnd (.fm true [(2, 0), (4, 0)] [(0, 0, 1, 1)]) .triv) = false := by decide +kernel

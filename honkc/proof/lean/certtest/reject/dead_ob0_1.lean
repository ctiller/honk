-- Wrong certificates for dead_ob0_1_cert (cases/dead_ob0_1.lean): the checker returns false.
-- the last FM step multiplier one too large
example : HonkCert.checkRoot [.var, .var, .var]
    [(.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩)), (.rel .ge ⟨0, [(1, 1)]⟩ ⟨0, []⟩), (.rel .lt ⟨0, [(1, 1)]⟩ ⟨0, [(1, 0)]⟩), (.rel .eq ⟨0, [(1, 2)]⟩ ⟨0, [(1, 1)]⟩), (.rel .gt ⟨0, [(1, 1)]⟩ ⟨200, []⟩)]
    []
    .ff
    (.fm false [(0, 1), (2, 0), (4, 0)] [(0, 1, 1, 1), (3, 2, 2, 1)]) = false := by decide +kernel
-- an FM step reading the wrong row (or the last input one row off)
example : HonkCert.checkRoot [.var, .var, .var]
    [(.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩)), (.rel .ge ⟨0, [(1, 1)]⟩ ⟨0, []⟩), (.rel .lt ⟨0, [(1, 1)]⟩ ⟨0, [(1, 0)]⟩), (.rel .eq ⟨0, [(1, 2)]⟩ ⟨0, [(1, 1)]⟩), (.rel .gt ⟨0, [(1, 1)]⟩ ⟨200, []⟩)]
    []
    .ff
    (.fm false [(0, 1), (2, 0), (4, 0)] [(1, 1, 1, 1), (3, 2, 1, 1)]) = false := by decide +kernel

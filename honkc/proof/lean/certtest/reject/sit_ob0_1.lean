-- Wrong certificates for sit_ob0_1_cert (cases/sit_ob0_1.lean): the checker returns false.
-- the last FM step multiplier one too large
example : HonkCert.checkRoot [.var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.not (.rel .eq ⟨0, [(1, 0)]⟩ ⟨0, []⟩))]
    []
    (.or (.or (.rel .ge ⟨-1, [(1, 0)]⟩ ⟨0, []⟩) (.rel .ge ⟨-1, [(1, 0)]⟩ ⟨0, []⟩)) (.rel .ge ⟨0, [(1, 0)]⟩ ⟨1, []⟩))
    (.gOrL (.gOrL (.hNe 1 (.fm false [(0, 0), (1, 0)] [(1, 0, 2, 1)]) (.fm true [(1, 0), (2, 0)] [(1, 0, 1, 1)])))) = false := by decide +kernel
-- an FM step reading the wrong row (or the last input one row off)
example : HonkCert.checkRoot [.var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.not (.rel .eq ⟨0, [(1, 0)]⟩ ⟨0, []⟩))]
    []
    (.or (.or (.rel .ge ⟨-1, [(1, 0)]⟩ ⟨0, []⟩) (.rel .ge ⟨-1, [(1, 0)]⟩ ⟨0, []⟩)) (.rel .ge ⟨0, [(1, 0)]⟩ ⟨1, []⟩))
    (.gOrL (.gOrL (.hNe 1 (.fm false [(0, 0), (1, 0)] [(0, 0, 1, 1)]) (.fm true [(1, 0), (2, 0)] [(1, 0, 1, 1)])))) = false := by decide +kernel
-- the first split pointing at the next hypothesis
example : HonkCert.checkRoot [.var]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.not (.rel .eq ⟨0, [(1, 0)]⟩ ⟨0, []⟩))]
    []
    (.or (.or (.rel .ge ⟨-1, [(1, 0)]⟩ ⟨0, []⟩) (.rel .ge ⟨-1, [(1, 0)]⟩ ⟨0, []⟩)) (.rel .ge ⟨0, [(1, 0)]⟩ ⟨1, []⟩))
    (.gOrL (.gOrL (.hNe 2 (.fm false [(0, 0), (1, 0)] [(1, 0, 1, 1)]) (.fm true [(1, 0), (2, 0)] [(1, 0, 1, 1)])))) = false := by decide +kernel

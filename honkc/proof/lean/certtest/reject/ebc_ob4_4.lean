-- Wrong certificates for ebc_ob4_4_cert (cases/ebc_ob4_4.lean): the checker returns false.
-- the last FM step multiplier one too large
example : HonkCert.checkRoot [.var, .var, .var, (.tdiv ⟨0, [(1, 2), (-1, 1)]⟩ 2), (.tmod ⟨0, [(1, 2), (-1, 1)]⟩ 2)]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.and (.and (.rel .le ⟨0, []⟩ ⟨0, [(1, 1)]⟩) (.rel .lt ⟨0, [(1, 1)]⟩ ⟨0, [(1, 2)]⟩)) (.rel .le ⟨0, [(1, 2)]⟩ ⟨0, [(1, 0)]⟩)), (.rel .ne ⟨2, []⟩ ⟨0, []⟩), (.rel .le ⟨0, [(1, 1)]⟩ ⟨0, [(1, 1), (1, 3)]⟩), (.rel .eq ⟨0, [(1, 1), (1, 3)]⟩ ⟨0, [(1, 1), (1, 3)]⟩), (.rel .lt ⟨0, [(1, 3)]⟩ ⟨0, [(1, 2), (-1, 1)]⟩)]
    [.len 0, .div 3 4]
    (.rel .lt ⟨0, [(1, 1), (1, 3)]⟩ ⟨0, [(1, 2)]⟩)
    (.fm true [(5, 0), (8, 0)] [(0, 1, 2, 1)]) = false := by decide +kernel
-- an FM step reading the wrong row (or the last input one row off)
example : HonkCert.checkRoot [.var, .var, .var, (.tdiv ⟨0, [(1, 2), (-1, 1)]⟩ 2), (.tmod ⟨0, [(1, 2), (-1, 1)]⟩ 2)]
    [(.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩), (.and (.and (.rel .le ⟨0, []⟩ ⟨0, [(1, 1)]⟩) (.rel .lt ⟨0, [(1, 1)]⟩ ⟨0, [(1, 2)]⟩)) (.rel .le ⟨0, [(1, 2)]⟩ ⟨0, [(1, 0)]⟩)), (.rel .ne ⟨2, []⟩ ⟨0, []⟩), (.rel .le ⟨0, [(1, 1)]⟩ ⟨0, [(1, 1), (1, 3)]⟩), (.rel .eq ⟨0, [(1, 1), (1, 3)]⟩ ⟨0, [(1, 1), (1, 3)]⟩), (.rel .lt ⟨0, [(1, 3)]⟩ ⟨0, [(1, 2), (-1, 1)]⟩)]
    [.len 0, .div 3 4]
    (.rel .lt ⟨0, [(1, 1), (1, 3)]⟩ ⟨0, [(1, 2)]⟩)
    (.fm true [(5, 0), (8, 0)] [(1, 1, 1, 1)]) = false := by decide +kernel

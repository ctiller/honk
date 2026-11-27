-- Wrong certificates for pdce_ob0_0_cert (cases/pdce_ob0_0.lean): the checker returns false.
-- the last FM step multiplier one too large
example : HonkCert.checkRoot [.var]
    [(.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩) (.rel .lt ⟨0, [(1, 0)]⟩ ⟨1000, []⟩))]
    []
    (.and (.or (.or (.or (.or (.rel .ge ⟨0, [(2, 0)]⟩ ⟨-9223372036854775808, []⟩) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨0, []⟩)) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨-9223372036854775806, []⟩)) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨0, [(1, 0)]⟩)) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨0, [(-1, 0)]⟩)) (.or (.or (.or (.rel .le ⟨0, [(2, 0)]⟩ ⟨9223372036854775807, []⟩) (.rel .le ⟨0, [(2, 0)]⟩ ⟨0, []⟩)) (.rel .le ⟨0, [(2, 0)]⟩ ⟨9223372036854775805, []⟩)) (.rel .le ⟨0, [(2, 0)]⟩ ⟨0, [(1, 0)]⟩)))
    (.gAnd (.gOrL (.gOrL (.gOrL (.gOrL (.fm true [(0, 0), (1, 0)] [(1, 0, 2, 1)]))))) (.gOrL (.gOrL (.gOrL (.fm true [(0, 1), (1, 0)] [(0, 1, 1, 1)]))))) = false := by decide +kernel
-- an FM step reading the wrong row (or the last input one row off)
example : HonkCert.checkRoot [.var]
    [(.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩) (.rel .lt ⟨0, [(1, 0)]⟩ ⟨1000, []⟩))]
    []
    (.and (.or (.or (.or (.or (.rel .ge ⟨0, [(2, 0)]⟩ ⟨-9223372036854775808, []⟩) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨0, []⟩)) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨-9223372036854775806, []⟩)) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨0, [(1, 0)]⟩)) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨0, [(-1, 0)]⟩)) (.or (.or (.or (.rel .le ⟨0, [(2, 0)]⟩ ⟨9223372036854775807, []⟩) (.rel .le ⟨0, [(2, 0)]⟩ ⟨0, []⟩)) (.rel .le ⟨0, [(2, 0)]⟩ ⟨9223372036854775805, []⟩)) (.rel .le ⟨0, [(2, 0)]⟩ ⟨0, [(1, 0)]⟩)))
    (.gAnd (.gOrL (.gOrL (.gOrL (.gOrL (.fm true [(0, 0), (1, 0)] [(0, 0, 1, 1)]))))) (.gOrL (.gOrL (.gOrL (.fm true [(0, 1), (1, 0)] [(0, 1, 1, 1)]))))) = false := by decide +kernel

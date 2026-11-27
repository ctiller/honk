-- Wrong reflections for tie_ff_ob3_3 (cases/tie_ff_ob3_3.lean): the tie check returns false.
example : HonkCert.tie [.var, .var]
    [⟨0, [(1, 0)]⟩, ⟨5, [(1, 1)]⟩]
    []
    (.and (.rel .le (.lit 0) (.leaf 0)) (.rel .lt (.leaf 0) (.leaf 1)))
    (.and (.rel .le ⟨0, []⟩ ⟨0, [(1, 0)]⟩) (.rel .lt ⟨0, [(1, 0)]⟩ ⟨5, [(1, 1)]⟩)) = true := by decide +kernel
-- `≤` for `<` (an implied but not equivalent relation)
example : HonkCert.tie [.var, .var]
    [⟨0, [(1, 0)]⟩, ⟨5, [(1, 1)]⟩]
    []
    (.and (.rel .le (.lit 0) (.leaf 0)) (.rel .le (.leaf 0) (.leaf 1)))
    (.and (.rel .le ⟨0, []⟩ ⟨0, [(1, 0)]⟩) (.rel .lt ⟨0, [(1, 0)]⟩ ⟨5, [(1, 1)]⟩)) = false := by decide +kernel

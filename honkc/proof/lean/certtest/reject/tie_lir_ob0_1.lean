-- Wrong reflections for tie_lir_ob0_1 (cases/tie_lir_ob0_1.lean): the tie check returns false.
example : HonkCert.tie [.var, .var, .var]
    [⟨1, [(1, 2)]⟩, ⟨1, [(1, 1)]⟩]
    []
    (.rel .eq (.leaf 0) (.leaf 1))
    (.rel .eq ⟨1, [(1, 2)]⟩ ⟨1, [(1, 1)]⟩) = true := by decide +kernel
-- `<` for `=`
example : HonkCert.tie [.var, .var, .var]
    [⟨1, [(1, 2)]⟩, ⟨1, [(1, 1)]⟩]
    []
    (.rel .lt (.leaf 0) (.leaf 1))
    (.rel .eq ⟨1, [(1, 2)]⟩ ⟨1, [(1, 1)]⟩) = false := by decide +kernel
-- the leaves swapped is still `=`: a leaf bound one off instead
example : HonkCert.tie [.var, .var, .var]
    [⟨2, [(1, 2)]⟩, ⟨1, [(1, 1)]⟩]
    []
    (.rel .eq (.leaf 0) (.leaf 1))
    (.rel .eq ⟨1, [(1, 2)]⟩ ⟨1, [(1, 1)]⟩) = false := by decide +kernel

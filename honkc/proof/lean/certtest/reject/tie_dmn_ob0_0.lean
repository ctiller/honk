-- Wrong reflections for tie_dmn_ob0_0 (cases/tie_dmn_ob0_0.lean): the tie check returns false.
example : HonkCert.tie [.var, (.tdiv ⟨0, [(1, 0)]⟩ 3), (.tmod ⟨0, [(1, 0)]⟩ 3)]
    [⟨0, [(1, 0)]⟩]
    []
    (.rel .eq (.add (.mul (.lit 3) (.tdiv (.leaf 0) (.lit 3))) (.tmod (.leaf 0) (.lit 3))) (.neg (.lit 7)))
    (.rel .eq ⟨0, [(3, 1), (1, 2)]⟩ ⟨-7, []⟩) = true := by decide +kernel
-- the remainder read as the quotient
example : HonkCert.tie [.var, (.tdiv ⟨0, [(1, 0)]⟩ 3), (.tmod ⟨0, [(1, 0)]⟩ 3)]
    [⟨0, [(1, 0)]⟩]
    []
    (.rel .eq (.add (.mul (.lit 3) (.tdiv (.leaf 0) (.lit 3))) (.tdiv (.leaf 0) (.lit 3))) (.neg (.lit 7)))
    (.rel .eq ⟨0, [(3, 1), (1, 2)]⟩ ⟨-7, []⟩) = false := by decide +kernel
-- the constant one off
example : HonkCert.tie [.var, (.tdiv ⟨0, [(1, 0)]⟩ 3), (.tmod ⟨0, [(1, 0)]⟩ 3)]
    [⟨0, [(1, 0)]⟩]
    []
    (.rel .eq (.add (.mul (.lit 3) (.tdiv (.leaf 0) (.lit 3))) (.tmod (.leaf 0) (.lit 3))) (.neg (.lit 8)))
    (.rel .eq ⟨0, [(3, 1), (1, 2)]⟩ ⟨-7, []⟩) = false := by decide +kernel
-- the product's constant one off
example : HonkCert.tie [.var, (.tdiv ⟨0, [(1, 0)]⟩ 3), (.tmod ⟨0, [(1, 0)]⟩ 3)]
    [⟨0, [(1, 0)]⟩]
    []
    (.rel .eq (.add (.mul (.lit 2) (.tdiv (.leaf 0) (.lit 3))) (.tmod (.leaf 0) (.lit 3))) (.neg (.lit 7)))
    (.rel .eq ⟨0, [(3, 1), (1, 2)]⟩ ⟨-7, []⟩) = false := by decide +kernel

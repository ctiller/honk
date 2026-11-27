-- Wrong reflections for tie_mwun_ob0_0 (cases/tie_mwun_ob0_0.lean): the tie check returns false.
example : HonkCert.tie []
    [⟨255, []⟩, ⟨1, []⟩]
    []
    (.rel .eq (.emod (.add (.leaf 0) (.leaf 1)) (.lit 65536)) (.lit 256))
    (.rel .eq ⟨256, []⟩ ⟨256, []⟩) = true := by decide +kernel
-- wrapped at 256
example : HonkCert.tie []
    [⟨255, []⟩, ⟨1, []⟩]
    []
    (.rel .eq (.emod (.add (.leaf 0) (.leaf 1)) (.lit 256)) (.lit 256))
    (.rel .eq ⟨256, []⟩ ⟨256, []⟩) = false := by decide +kernel

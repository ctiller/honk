-- Wrong reflections for tie_crbs_ob0_0 (cases/tie_crbs_ob0_0.lean): the tie check returns false.
example : HonkCert.tie []
    [⟨0, []⟩]
    [(.rel .ne ⟨1, []⟩ ⟨0, []⟩)]
    (.bleaf 0)
    (.rel .ne ⟨1, []⟩ ⟨0, []⟩) = true := by decide +kernel
-- negated
example : HonkCert.tie []
    [⟨0, []⟩]
    [(.rel .ne ⟨1, []⟩ ⟨0, []⟩)]
    (.not (.bleaf 0))
    (.rel .ne ⟨1, []⟩ ⟨0, []⟩) = false := by decide +kernel

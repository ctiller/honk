-- MUST FAIL: tie_crbs_ob0_0 with P negated (P false), its reflection to match
def ob0_0_P (l0 : Bool) : Prop :=
  (¬ (l0 = true))
theorem tie_crbs_ob0_0_not (_h0 : (False ∨ True)) :
    ob0_0_P (decide ((1 : Int) ≠ (0 : Int))) :=
  HonkCert.tied []
    []
    [(.or .ff .tt)]
    []
    (.rel .ne ⟨1, []⟩ ⟨0, []⟩)
    .triv
    [⟨0, []⟩] [(decide ((1 : Int) ≠ (0 : Int)))]
    [(.rel .ne ⟨1, []⟩ ⟨0, []⟩)]
    (.not (.bleaf 0))
    (by decide +kernel)
    trivial trivial ⟨_h0, trivial⟩ ⟨decide_eq_true_iff, trivial⟩

-- call_requires_boolean_snapshot_ok.honk ob0_0: a bool leaf: decide of its proposition (HonkCert.tied)
def ob0_0_P (l0 : Bool) : Prop :=
  (l0 = true)
theorem tie_crbs_ob0_0 (_h0 : (False ∨ True)) :
    ob0_0_P (decide ((1 : Int) ≠ (0 : Int))) :=
  HonkCert.tied []
    []
    [(.or .ff .tt)]
    []
    (.rel .ne ⟨1, []⟩ ⟨0, []⟩)
    .triv
    [⟨0, []⟩] [(decide ((1 : Int) ≠ (0 : Int)))]
    [(.rel .ne ⟨1, []⟩ ⟨0, []⟩)]
    (.bleaf 0)
    (by decide +kernel)
    trivial trivial ⟨_h0, trivial⟩ ⟨decide_eq_true_iff, trivial⟩

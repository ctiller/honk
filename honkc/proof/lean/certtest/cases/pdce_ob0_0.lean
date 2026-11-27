-- build/xcheck/proof_decl_call_evidence_ok.ok.lean ob0_0 (raw): disjunction goal with i64-range literals
theorem pdce_ob0_0_cert (v_x_a0 : Int) (_h0 : ((((0 : Int) + (1 : Int) * v_x_a0) ≥ (0 : Int)) ∧ (((0 : Int) + (1 : Int) * v_x_a0) < (1000 : Int)))) :
    ((((((((0 : Int) + (2 : Int) * v_x_a0) ≥ (-9223372036854775808 : Int)) ∨ (((0 : Int) + (2 : Int) * v_x_a0) ≥ (0 : Int))) ∨ (((0 : Int) + (2 : Int) * v_x_a0) ≥ (-9223372036854775806 : Int))) ∨ (((0 : Int) + (2 : Int) * v_x_a0) ≥ ((0 : Int) + (1 : Int) * v_x_a0))) ∨ (((0 : Int) + (2 : Int) * v_x_a0) ≥ ((0 : Int) + (-1 : Int) * v_x_a0))) ∧ ((((((0 : Int) + (2 : Int) * v_x_a0) ≤ (9223372036854775807 : Int)) ∨ (((0 : Int) + (2 : Int) * v_x_a0) ≤ (0 : Int))) ∨ (((0 : Int) + (2 : Int) * v_x_a0) ≤ (9223372036854775805 : Int))) ∨ (((0 : Int) + (2 : Int) * v_x_a0) ≤ ((0 : Int) + (1 : Int) * v_x_a0)))) :=
  HonkCert.sound [v_x_a0]
    [.var]
    [(.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩) (.rel .lt ⟨0, [(1, 0)]⟩ ⟨1000, []⟩))]
    []
    (.and (.or (.or (.or (.or (.rel .ge ⟨0, [(2, 0)]⟩ ⟨-9223372036854775808, []⟩) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨0, []⟩)) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨-9223372036854775806, []⟩)) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨0, [(1, 0)]⟩)) (.rel .ge ⟨0, [(2, 0)]⟩ ⟨0, [(-1, 0)]⟩)) (.or (.or (.or (.rel .le ⟨0, [(2, 0)]⟩ ⟨9223372036854775807, []⟩) (.rel .le ⟨0, [(2, 0)]⟩ ⟨0, []⟩)) (.rel .le ⟨0, [(2, 0)]⟩ ⟨9223372036854775805, []⟩)) (.rel .le ⟨0, [(2, 0)]⟩ ⟨0, [(1, 0)]⟩)))
    (.gAnd (.gOrL (.gOrL (.gOrL (.gOrL (.fm true [(0, 0), (1, 0)] [(1, 0, 1, 1)]))))) (.gOrL (.gOrL (.gOrL (.fm true [(0, 1), (1, 0)] [(0, 1, 1, 1)])))))
    (by decide +kernel) ⟨rfl, trivial⟩ trivial ⟨_h0, trivial⟩

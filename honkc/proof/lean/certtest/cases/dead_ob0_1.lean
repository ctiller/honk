-- certtest/src/dead_ok.honk ob0_1 (honkc obligations, lean-export build/honkc.new): dead VC (a continue no path reaches), hyps -> False
theorem dead_ob0_1_cert (v_n_a0 : Int) (atom_1_a1 : Int) (atom_2_a2 : Int) (_h0 : ((((0 : Int) + (1 : Int) * v_n_a0) ≥ (0 : Int)) ∧ (((0 : Int) + (1 : Int) * v_n_a0) ≤ (100 : Int)))) (_h1 : (((0 : Int) + (1 : Int) * atom_1_a1) ≥ (0 : Int))) (_h2 : (((0 : Int) + (1 : Int) * atom_1_a1) < ((0 : Int) + (1 : Int) * v_n_a0))) (_h3 : (((0 : Int) + (1 : Int) * atom_2_a2) = ((0 : Int) + (1 : Int) * atom_1_a1))) (_h4 : (((0 : Int) + (1 : Int) * atom_1_a1) > (200 : Int))) :
    False :=
  HonkCert.sound [v_n_a0, atom_1_a1, atom_2_a2]
    [.var, .var, .var]
    [(.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩)), (.rel .ge ⟨0, [(1, 1)]⟩ ⟨0, []⟩), (.rel .lt ⟨0, [(1, 1)]⟩ ⟨0, [(1, 0)]⟩), (.rel .eq ⟨0, [(1, 2)]⟩ ⟨0, [(1, 1)]⟩), (.rel .gt ⟨0, [(1, 1)]⟩ ⟨200, []⟩)]
    []
    .ff
    (.fm false [(0, 1), (2, 0), (4, 0)] [(0, 1, 1, 1), (3, 2, 1, 1)])
    (by decide +kernel) ⟨rfl, rfl, rfl, trivial⟩ trivial ⟨_h0, _h1, _h2, _h3, _h4, trivial⟩

-- loop_invariant_range_ok.honk ob0_1: a loop's back edge: leaves bound to terms over hypotheses' atoms (HonkCert.tied)
def ob0_1_P (l0 : Int) (l1 : Int) : Prop :=
  (l0 = l1)
theorem tie_lir_ob0_1 (v_n_a0 : Int) (atom_1_a1 : Int) (atom_2_a2 : Int) (_h0 : ((((0 : Int) + (1 : Int) * v_n_a0) ≥ (0 : Int)) ∧ (((0 : Int) + (1 : Int) * v_n_a0) ≤ (100 : Int)))) (_h1 : (((0 : Int) + (1 : Int) * atom_1_a1) ≥ (0 : Int))) (_h2 : (((0 : Int) + (1 : Int) * atom_1_a1) < ((0 : Int) + (1 : Int) * v_n_a0))) (_h3 : (((0 : Int) + (1 : Int) * atom_2_a2) = ((0 : Int) + (1 : Int) * atom_1_a1))) :
    ob0_1_P ((1 : Int) + (1 : Int) * atom_2_a2) ((1 : Int) + (1 : Int) * atom_1_a1) :=
  HonkCert.tied [v_n_a0, atom_1_a1, atom_2_a2]
    [.var, .var, .var]
    [(.and (.rel .ge ⟨0, [(1, 0)]⟩ ⟨0, []⟩) (.rel .le ⟨0, [(1, 0)]⟩ ⟨100, []⟩)), (.rel .ge ⟨0, [(1, 1)]⟩ ⟨0, []⟩), (.rel .lt ⟨0, [(1, 1)]⟩ ⟨0, [(1, 0)]⟩), (.rel .eq ⟨0, [(1, 2)]⟩ ⟨0, [(1, 1)]⟩)]
    []
    (.rel .eq ⟨1, [(1, 2)]⟩ ⟨1, [(1, 1)]⟩)
    (.gEq (.fm true [(3, 0), (4, 0)] [(1, 0, 1, 1)]) (.fm true [(3, 1), (4, 0)] [(0, 1, 1, 1)]))
    [⟨1, [(1, 2)]⟩, ⟨1, [(1, 1)]⟩] [] []
    (.rel .eq (.leaf 0) (.leaf 1))
    (by decide +kernel)
    ⟨rfl, rfl, rfl, trivial⟩ trivial ⟨_h0, _h1, _h2, _h3, trivial⟩ trivial

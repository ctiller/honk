-- mixed_width_unsigned_narrow_left_ok.honk ob0_0: an unsigned wrap `% 65536` of constants (HonkCert.tied)
def ob0_0_P (l0 : Int) (l1 : Int) : Prop :=
  (((l0 + l1) % 65536) = (256 : Int))
theorem tie_mwun_ob0_0 :
    ob0_0_P (255 : Int) (1 : Int) :=
  HonkCert.tied []
    []
    []
    []
    (.rel .eq ⟨256, []⟩ ⟨256, []⟩)
    .triv
    [⟨255, []⟩, ⟨1, []⟩] [] []
    (.rel .eq (.emod (.add (.leaf 0) (.leaf 1)) (.lit 65536)) (.lit 256))
    (by decide +kernel)
    trivial trivial trivial trivial

# The cast's place and instance comparison

`refinement_cast_reject` has no witness, so honki skips it and nothing
evidences the cast's obligation at `as`; `loop_invariant_undischarged_reject`
passes with instance comparison removed, so that comparison is unevidenced.

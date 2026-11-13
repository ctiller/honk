# A case pins non-contract report text

`tests/proofs/requires_check_reports_call.honk` pins the text
`requires_check_reports_call.honk:34)`, but language §9.3 makes a Check's
report text non-contract; nine existing cases use the same form. Fix: pin
only the stable prefix and the reported line.

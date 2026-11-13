# Proof-dependent cases in honkc's lag

`tests/baseline/honkc.txt` lists 14 proof-dependent ok cases under lag
(`call_owner_alias_ok`, `callee_local_*_discharge_ok`, `array_*_ok`,
`spec_and_proof_fn`) because honki passes them, but honki judges no proof
(targets §5.2); they are incomplete.

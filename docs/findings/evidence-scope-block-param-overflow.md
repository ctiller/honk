# `evidence_scope_block_param_call_ok` relies on an unproven overflow

In `tests/proofs/evidence_scope_block_param_call_ok.honk`, the trailing
block `{ k => n--; }` decrements a captured `i64` that nothing bounds, with
no evidence. The floor (`docs/design/04.2-proof-automation.md`) proves no
bound for it, so its `Check::overflow` obligation is unproven and
`expect: "ok"` does not follow. This is the defect class of
`docs/findings/stmt-evidence-claims-overflow.md`.

Fix: `n--;⚠️`.

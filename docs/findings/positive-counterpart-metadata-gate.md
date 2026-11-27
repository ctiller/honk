# Positive counterpart metadata conflicts with the repository gate

At upstream `3af2fd58fc39b972f04a72443dd48748cd84d3b4`,
`tests/lifetimes/index_of_holder_same_array_branches_ok.honk` declares
`expect: "ok"` and names
`tests/errors_tc/index_of_holder_same_array_branches_reject.honk` as its
counterpart. That counterpart declares `expect: "reject"`.

The unchanged `crates/honk0/tests/repo_gates.rs` requires every named
counterpart to contain `expect: "ok"`, including counterparts named by
positive cases. A fresh run of its
`enforce_acceptance_test_frontmatter_links` check fails on this pair.
The snapshot used exact upstream test and rule bytes; no local baseline
or test edits were involved.

`docs/rules/testing.md` describes counterpart metadata for rejection
tests as naming a valid neighbor. Clarify whether positive cases may
also name rejecting neighbors, then align the metadata or gate with
that decision. The protected acceptance files remain unchanged.

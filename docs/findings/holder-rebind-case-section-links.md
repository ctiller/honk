# Holder rebinding case lacks section links

At upstream `121ed87ba656018c063fc510896508bbb7d05ea1`,
`tests/errors_tc/holder_field_rebind_initial_root_reject.honk` names three
design files without heading fragments. `docs/rules/testing.md` requires
each spec entry to resolve to a heading; the unchanged
`crates/honk0/tests/repo_gates.rs` rejects this frontmatter.

The files exist. Restore appropriate reviewed heading links without
changing the program or rejection oracle.

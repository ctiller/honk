# `u64_cmp_let_nested_written` cites a question, not the specification

`tests/errors_tc/u64_cmp_let_nested_written.honk` justifies its position
with "(HK8)", which nothing in the repository defines. Its rule, that a
u64 comparison's let error is reported at the later of its two places in
the source, is in no section. Fix: state the rule in language §6.1 beside
the let rule, and cite §6.1.

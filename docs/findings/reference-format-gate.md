# Reference sources fail the canonical formatting gate

At upstream `3af2fd58fc39b972f04a72443dd48748cd84d3b4`, the unchanged
`crates/honk0/tests/repo_gates.rs` reports 47 upstream reference files
noncanonical, including `honki/check/ownstore.honk` and
`honki/check/frozen.honk`. The earlier `121ed87ba` snapshot reported 46.
None is listed in the upstream formatter
baseline. The formatter implementation matches upstream exactly.

The observation used honk0 SHA-256
`e255e48fe919fbef821d168fab102312a471fb2808446261c93868dea123b9c2`.
The individual check is
`honk0 run honkfmt/main.honk -- --check honki/check/ownstore.honk`.
A second compiler has not reproduced this verdict.

Resolve the formatting discrepancy through reference-contract review;
do not hide it by adding local baseline allowances. The protected
reference files remain unchanged.

# Migrate `GS_STACK_RESERVE` tests to `stack_reserve` frontmatter and honor it in `honki`

`docs/rules/testing.md` and targets §5.1
(`docs/design/05-reference-semantics.md`) now specify `stack_reserve` (integer
bytes) as a recognized frontmatter key overriding the target's data-stack
reservation for both compilers and `honki`.

Migrate `tests/runtime/bulk_default_overflow.honk` and
`tests/runtime/stack_reserve_pages.honk` from `// runtime-define:
GS_STACK_RESERVE=...` comments to `stack_reserve:` frontmatter, and implement
`stack_reserve` support in `honki`, `honk0`, and `honkc` test runners.

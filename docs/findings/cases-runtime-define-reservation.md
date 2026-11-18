# Cases whose outcome rests on a `runtime-define` comment

`tests/runtime/bulk_default_overflow.honk` and
`tests/runtime/stack_reserve_pages.honk` expect a data-stack overflow
only under `// runtime-define: GS_STACK_RESERVE=...`, a comment
`docs/rules/testing.md` does not recognize as frontmatter. A run's
reservation is the target's (`docs/design/05-reference-semantics.md`
§5.1: 2 GiB for the host C target), which `honki` uses, so both runs end
normally there (`1000000`, `100500`, exit 0).

Options: make the reservation a recognized frontmatter key that `honki`
reads as a stack parameter (§5.1); or move these cases to a
compiler-runtime suite outside the acceptance contract.

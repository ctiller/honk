# Two ok cases' oracles depend on a reservation no key states

`tests/runtime/bulk_default_overflow.honk` and
`tests/runtime/stack_reserve_pages.honk` expect `exit: 70` with a data
stack overflow, which only happens under the reservation their
`// runtime-define: GS_STACK_RESERVE=...` comment sets. That comment is no
frontmatter key (`docs/rules/testing.md` lists the recognized ones), and
`docs/design/05-reference-semantics.md` §5.1 gives the host C target a
2 GiB data-stack reservation, under which both programs complete (1000000
and 100500 bytes pushed): `honki` prints `1000000` / `100500` and exits 0.

Fix (undecided): a frontmatter key for the reservation (the run's stack
parameters, §5.1) that every runner honors, or oracles stated for the
target's own reservation.

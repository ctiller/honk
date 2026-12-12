# `lower(p)` under verified trust is not specified

`docs/design/05.3-compiled-code-and-lower.md` says a pass is verified once
its part of the correspondence with `honki` is proved, and tools §7.1 that
no lowering pass is yet, so `build`, `run` and `test` under
`--trust=verified` end in an error. Neither says what a compile-time
`lower(p)` does when its trust is `Verified` (the command's
`--trust=verified` through `Inherit`, or a `*With(opts)` handler's
`trust`).

`honkc` lowers it with the passes it has: `honkc check --trust=verified`
of a program that reaches `lower(inner::main)` runs `honkc lower-emit -O0
--trust=verified`, which exits 0 and prints the C99 that
`--trust=unverified -O0` prints. Those bytes come from no verified pass.
No tools §7.1 command shows them today: a program that lowers
`inner::main` under `with std::lower::HostC` checks, builds and runs, but
a verified `build` or `run` of it is refused, and `HostCWith`, which could
ask for `Verified` trust beside an unverified command, is not implemented.
`honkc check --trust=verified` of that program exits 0, and would tell the
two options below apart.

To decide: either `lower(p)` under `Verified` trust is an error at the
call until a verified pass covers `p` (the hard rule of tools §7.1 applied
to compile-time lowering), or §5.3 says the hard rule binds commands only
and what `Verified` selects for a `lower`. The first rejects programs that
are accepted today.

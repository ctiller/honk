# honkc spends minutes on a non-fixed local in a function on a large recursive cycle

Language §7.8 (`docs/design/language/07.8-recursion.md`, Non-fixed local
restrictions) makes a call into a function's own recursive cycle an
error while a non-fixed local is in scope. With such a local, `honkc
check` takes far longer than without, more so as the cycle grows.

In `honki/check/retroots.honk`, `call_roots` is on a large cycle through
`owner` and `arg_root`. Giving it `var caps: i64[>..] = [];`, pushed to in
its term loop and read after its argument loop (calls into that cycle),
made both `honkc check main.honk` and `honkc build` of `honki/driver/main.honk`
reach the 600 s timeout (about 597 s user each; the variant is
`while.patch` beside this draft). The same tree without the local takes
65 s and 71 s user. An earlier build reading `caps` with a `for` loop
was stopped after 6 min of CPU. No variant run finished, so its
verdict is unknown; a 27-line program of the same shape
(`cycle-local-small.honk`) gets the §7.8 error at once.

A generated program (`gen.py` here), a cycle `h0 → … → h399 → h0`,
each `hi` calling the next `b` functions and `h0` holding a `var caps:
i64[>..]` across its calls, shows the extra cost (user time, error
reported vs no local): b=2 2.7 s vs 0.10 s; b=12 8.2 s vs 1.5 s; b=24
16.8 s vs 4.8 s. At b=6: 1.3 s vs 0.13 s for 200 functions, 4.4 s vs
0.49 s for 400. Cycles of 800 functions stop at "compile-time call path too deep" with or without
the local.

Options: memoize which functions are on a caller's cycle once per
strongly connected component (`honkc/tc/tc_calls_cycle.honk`), report
the first offending call and stop, or both.

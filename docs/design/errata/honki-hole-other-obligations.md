# honki doesn't stop at a false invariant, measure or refinement

Targets §5.1 and §5.2 end the run at a hole wherever an obligation without
`runtime_check()` is found false (an assert, an ensures, an invariant, a
measure), but `honki/run/stmt.honk`'s `run_head` records a false loop
`invariant` or `decreases` and continues, and a false `let` refinement
doesn't end the run: a loop with `invariant i < 2;` over 5 iterations
prints past it and exits 0, and `let y: i64 where it > 0 = 0;` completes.
Fix: honki ends the run with the hole outcome at each.

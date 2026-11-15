# honki binds any temporary to a plain T& parameter

`honki/check/call.honk` and `constness.honk` pass any non-place, non-call
argument to a plain `T&` read-only, so `honki` accepts `rd(7)`, `rd(n + 3)`
and `rds(S { a: 3, b: 4 })`, against language §3.8 (references bind
lvalues), while still rejecting call results (`rd(mk())`), which §9.2 lists
among temporaries too. `honk0` and `honkc` reject all five. Fix: limit the
read-only path to views into §9.2 temporaries (field paths and slices),
restore "must name storage" otherwise, and add a rejection case.

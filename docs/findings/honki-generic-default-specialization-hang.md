# honki hangs on a generic default that instantiates ever larger types

Language §7.8 (`docs/design/language/07.8-recursion.md`) rejects a call
chain past 16 active specializations. `fn f<T>(n: i64, a: i64 =
f<T[]>(0)) -> i64 { n }` called as `f<u8>(1)` makes `honki check` run
until a 60 s timeout (exit 143), on main and since parameter defaults
count as a call's arguments: each instance's omitted default instantiates
`f<T[]>`, whose default does the same, and nothing counts those
specializations. Fix: count a default's instantiations in the same
specialization limit as ordinary calls. Needs a reject case first.

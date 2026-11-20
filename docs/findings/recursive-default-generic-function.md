# A generic function's recursive default is still rejected

`docs/design/language/07.1-declarations-and-generics.md` lets defaults take
part in recursive cycles, a default being the omitted call argument under
`docs/design/language/07.8-recursion.md`; it makes no exception for
generic functions, whose defaults are typechecked at each call omitting
them.

`tests/typing/param_default_self_recursive_ok.honk` and
`tests/typing/param_default_mutual_recursive_ok.honk` cover non-generic
functions only. Honk0 and honkc run those by giving each default that can
reach itself a function returning its value (`crates/honk0/src/default_thunks.rs`,
`honkc/front/default_thunks.honk`), made for non-generic top-level
functions alone.

An invented program declared `atomic depth: i64 = 3;`,
`fn dec() -> bool { depth.add(-1); depth.load() > 0 }` and
`fn f<T>(a: i64 = if dec() { f<T>() } else { 7 }) -> i64 { a }`, then
printed `f<u8>()`. Both compilers reject it at the inner call: "the default
of parameter a of f leads to this call, which takes it again (§7.1)". The
non-generic form prints 7.

No acceptance case covers a generic function's recursive default. Add one
(and its non-fixed-result neighbor), and give such a default a function
generic over the caller's bindings.

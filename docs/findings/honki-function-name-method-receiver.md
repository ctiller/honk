# honki does not read `f.g()` with a function name `f` as `g(f)`

`docs/design/language/07.1-declarations-and-generics.md` (§7.1): "Method
syntax `x.f(a)` resolves via Uniform Function Call Syntax to `f(x, a)`",
whose step 3 is "Otherwise `f` is looked up as any name is".
`tests/errors_tc/optional_recursive_value_chain.honk` (line 20) writes
`relay.apply()`, `relay` a nested function and `apply<{F}>()`.

`honki check` rejects the case at 19:18 ("a function value must be a
function name or block literal", at `apply(clear)` in `relay`), before the
narrowing error the case expects at 24:22. A probe with only `clear`,
`apply`, `relay` and `fn pass() { relay.apply(); }` in `main` gives the
same error at `apply(clear)`, and without `pass` it runs; `honkc` runs the
probe. At top level, `hi.apply()` gives "unknown variable: hi".

Fix: when a method call's receiver names a function and no value, check
it as the free call with the function as its first argument
(`honki/check/call.honk`).

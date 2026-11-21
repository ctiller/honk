# honki verdicts on explicit generic arguments and binders no case pins

Each needs an acceptance case under `tests/`. Programs use
`fn answer() -> i64 { 19 }` and `fn call<T>() -> i64 { 0 }`.

Rejected (main accepted, printing 0), by `honki/check/generic.honk`
(`infer_call`): `docs/design/language/07.1-declarations-and-generics.md`
binds an explicit argument to a type parameter as a type, and
`docs/design/language/11.1-modules-and-globals.md` makes using a name as
another kind an error.
1. `let answer = 23; call<answer>()`: "answer is a variable, not a type".
2. `fn inner() -> i64 { 3 }` nested in `outer`, then `call<inner>()`
   there: "inner is a function, not a type".
3. `call<answer>()` with a second overload `fn answer(x: i64) -> i64`:
   "answer is a function, not a type".

Rejected (main accepted, printing 19) with `fn call<{F}>() -> i64 { F() }`,
by `honki/check/funval.honk` (`fn_type_arg`): an explicit function name
resolves where written (`docs/design/language/07.6-static-function-values.md`),
and a value declared inside the function hides the global function.
4. `fn outer(answer: i64) -> i64 { call<answer>() }` and
   `for answer in 0..2 { ... call<answer>() ... }`: "a function value must
   be a function name or block literal".

Not defined yet (main accepted, printing 0): `call<::answer>()` gives
"honki does not define this yet: unknown type: answer", as does a plain
`call<answer>()` when the program declares `answer` as a global, or
anywhere as a type, namespace, capability, handler or program.

Rejected (main accepted, printing 7), by `honki/check/patterns.honk`
(`check_arm`; `docs/design/language/08-adts-in-use.md` binds a resizable
ADT's payload by value only): with `enum E { One, Many { xs: i64[>..] },
Value { n: i64 } }` and `struct Holder { r: E..& }`, `match h.r { Value &m
=> { print(f"{m.n}"); }, ... }` in `fn show(h: Holder)` with no assignment
in the arm: "cannot bind the payload of resizable E by reference".

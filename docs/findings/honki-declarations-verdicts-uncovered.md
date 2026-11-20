# honki verdicts on explicit generic arguments no case pins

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

Not defined yet (main accepted, printing 0): `call<::answer>()` gives
"honki does not define this yet: unknown type: answer", as does a plain
`call<answer>()` when the program declares `answer` as a global, or
anywhere as a type, namespace, capability, handler or program.

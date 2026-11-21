# honki verdicts on block-local nominal identity no case pins

Each needs an acceptance case. `docs/design/language/03.2-structs.md`: a
local struct or enum's identity includes all type and static-function
arguments of every enclosing function, used or not;
`honki/check/localtypes.honk` now follows it for local structs.

With `fn make<T>(x: T) { struct Box { v: i64 } Box { v: 3 } }` and
`fn same<V>(a: V, b: V) -> bool { true }`, main accepted, honki now
rejects:
1. `same(make(1), make(true))`: `no matching overload for call to same`;
   the same for `fn make(x)`, an untyped parameter (§7.1).
2. `var a = make(5); a = make(true);`: `expected a value of type Box, got
   Box` (the message names neither instance's arguments).

Main did not define, honki now accepts (a result holding a local struct
whose field names an enclosing type parameter):
3. `fn make<T>(x: T) { struct Box { value: T } Box { value: x } }` with
   `let a = make(5); let b = make(true);`, printing `a.value` and
   `b.value`: 5 true.

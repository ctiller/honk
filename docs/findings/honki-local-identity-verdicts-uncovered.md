# honki verdicts on block-local nominal identity no case pins

Each needs an acceptance case. `docs/design/language/03.2-structs.md`: a
local struct or enum's identity includes all type and static-function
arguments of every enclosing function, used or not;
`honki/check/localtypes.honk` now follows it for local structs and enums.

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

Main rejected (`unknown type: T`), honki now accepts:
4. `fn make<T>(x: T) -> T { enum E { A { v: T }, B } let e = E.A { v: x };
   match e { A y => y.v, B => x } }`: `make(1)`, `make(true)` print 1 true;
   with `E` a field of a local `struct S { e: E, n: i64 }` built as
   `S { e: E.B, n: 2 }`; and `enum E<Q> { A { v: Q, w: T }, B }` with
   `let e: E<i64> = E.A { v: 4, w: x };`.

Main accepted, honki now rejects:
5. `fn make<T>(x: T) { enum E { A { v: i64 }, B } let e: E = E.A { v: 1 };
   e }` with `same(make(1), make(true))`: `no matching overload for call
   to same`.

Rejected at the call (`no matching overload for call to same`) instead of
at the second argument (main: `expected a value of type Box<i64,
bool>.Value, got Box<i64, i64>.Value`), §7.7:
6. `enum Box<T, U> { Value { value: T }, Empty { u: U } }`,
   `fn make2<T, U>(x: T, ignored: U) { Box<T, U>.Value { value: x } }`
   and `same(make2(1, true), make2(2, 3))`.

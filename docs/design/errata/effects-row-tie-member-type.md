# A written row's tie is chosen at run time, its type at compile time

Effects §3.1 gives a tie among instantiations the written row alone names
to the one whose handler is innermost where the call runs, so a member whose
result names `T` has no static type. With `capability G<T> { fn get() -> T; }`,
`fn f() -> i64 / { G<i64>, G<bool> } { G::get() + 1 }` called under
`with G<i64>` (5) and an inner `with G<bool>` (`true`): `honki` types the
call `i64`, runs `G<bool>`'s member and prints 2; `honk0` and `honkc` type
it `bool` and reject the `+`; `honki` before 4534525b printed 6. Fix: make
a tie among instantiations whose member signatures differ a compile error.

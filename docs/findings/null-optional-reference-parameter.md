# Whether `null` binds a `T?&` parameter is unstated

`tests/typing/typeless_argument_order.honk` expects `some_ref(null, n)`
and `some_ref_last(n, null)`, with `fn some_ref<T>(x: T?&, y: T&)`, to
print `0`: `null` given for a reference to an optional. Nothing in
`docs/design/language/07.2-parameter-passing.md`, §3.8 (`&` of a
temporary is an error; `null` is the empty value of any optional type) or
§7.7 (`null` binds no type variable) says whether a reference parameter
takes `null` (a temporary optional, as a `const` slice parameter takes a
literal under §4.2, or no place at all). `honkc` accepts the generic
calls but rejects the plain `fn f(x: i64?&)` called as `f(null)` ("cannot
pass void? as i64?&"); `honki` now reports `does not define this yet`.

Options: a reference parameter to an optional takes `null` as a read-only
temporary (the case stands; the plain call is accepted too), or it takes
only a place (the case's two calls passing `null` to a reference, lines 75-76,
are errors and move to rejection
cases).

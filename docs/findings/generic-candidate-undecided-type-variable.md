# Whether a generic overload whose type variable nothing decides is a candidate

`docs/design/language/07.1-declarations-and-generics.md` ranks a candidate
by its worst argument match, ties being errors, and
`docs/design/language/07.7-generics-and-monomorphization.md` makes a call
where nothing decides `T` a `cannot infer` error, but neither says whether
such a generic still takes part in ranking beside a concrete overload.
With `fn f<T>(xs: T[]) -> i64 { 1 }` and `fn f(xs: i64[]) -> i64 { 2 }`,
`f([])` is "ambiguous call to f" in `honki` (`honki/check/overload.honk`,
`generic_rank` ranking `[]` a coercion), while honk0 and honkc print 2.
`tests/errors_tc/typeless_argument_overload_ambiguous.honk` decides only a
`[]` beside an argument that binds `T`.

Options: (a) a generic none of whose arguments decide a type variable does
not match, so the concrete overload is chosen; (b) it ranks as a coercion
and the call is ambiguous. A case for the chosen reading.

# honki finds generic optional and array overloads ambiguous for null or []

`docs/design/language/03.8-references.md` makes `null` "the empty value of
any optional type", and §7.1 ranks a candidate by its worst argument
match, so a candidate whose parameter cannot take an argument does not
match. With

```honk
fn h<T>(x: T?) -> i64 { return 2; }
fn h<T>(xs: T[]) -> i64 { return 1; }
```

`h<i64>(null)` and `h<i64>([])` are each rejected by `honki` as "ambiguous
call to h", as are `h(null, 1)` and `h([], 1)` with a second parameter
`y: T` on both; `honkc` prints `2`, `1`, `2`, `1`. `honki` tells such concrete
overloads apart (`tests/typing/overload_null_or_empty_array.honk`), not
these generic ones (`honki/check/overload.honk`).

Fix: rank `null` and `[]` against a generic candidate's parameter as
against a concrete one: `null` by optionals only, `[]` by the array
family.

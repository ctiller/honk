# Generic overload with bare type parameter `T` stays ambiguous against `T?` for `null`

`docs/design/language/03.8-references.md` makes `null` the empty value of any
optional type, and §7.1 excludes candidates whose parameter cannot take an
argument. With:

```honk
fn f<T>(x: T) -> i64 { return 1; }
fn f<T>(x: T?) -> i64 { return 2; }
```

`f<i64>(null)` is accepted by `honk0`, but `honki check` rejects it as
`ambiguous call to f: multiple overloads match equally well`, because
`empty_fits` in `honki/check/overload.honk` returns `true` for any bare type
parameter `T` without checking whether `T` is explicitly bound to a non-optional
type.

Fix: when explicit type arguments are supplied, check the substituted type of a
bare type parameter in `empty_fits` (`honki/check/overload.honk`).

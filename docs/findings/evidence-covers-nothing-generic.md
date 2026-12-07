# Evidence covering nothing in generic code

`docs/design/04.8-evidence-scope.md` makes evidence covering no obligation a
compile error. Specializations are checked separately
(`docs/design/language/07.7-generics-and-monomorphization.md`), and unsigned
and float arithmetic raise no check
(`docs/design/language/06.2-integer-semantics.md`):

```honk
fn add<T>(a: T, b: T) -> T { (a + b)⚠️ }   // valid at i64, nothing at u8
```

The same holds for `const for` over fields of mixed types. The rejection
phase is also unstated.

Options: judge "covers nothing" across all specializations (an error only
if no specialization has an obligation), or per specialization.

# Does an unannotated `let` bound to an annotated constant adapt?

```honk
let LIMIT: i64 = 1;
fn f(x: u8) -> i64 { let k = LIMIT; let r = x + k; return r as i64; }
// main: print(f"{f(255)}")
```

`k` is unannotated and its initializer is a compile-time constant that has a
declared type. The text reads both ways:

1. **`k` adapts.** `docs/design/language/03.1-scalars.md` (§3.1): "unannotated
   `let` bindings (global or local) whose initializers are compile-time
   constant expressions, have exact compile-time values of type `int`", and
   "unannotated integer/float named constants [...] adapt at each use site
   just as literals do". Its list of constant initializers includes "a named
   constant", without excluding an annotated one. `k` adapts to `u8`, the sum
   wraps, and `f(255)` is 0.
2. **`k` has `LIMIT`'s type.** Only unannotated named constants adapt, so
   `LIMIT` is an `i64`. `docs/design/language/06.3-conversions.md` (§6.3) says,
   for floats, that "an explicit type or suffix [...] fixes the type". An
   `i64` value initializes `k`, which is an `i64`, and `f(255)` is 256.

Implementations, for `f(255)` and variants of the first line of `f`:

| | honki | honkc | honk0 |
|---|---|---|---|
| `let k = LIMIT;` | 256 | 256 | 0 |
| `let a: i64 = 1; let k = a;` | 256 | 256 | 0 |
| `let k = 1;` | 0 | 0 | 0 |
| `let k = FREE;`, global `let FREE = 1;` | 0 | 0 | 0 |
| no `k`, `x + LIMIT` | 256 | 256 | 256 |

honkc gives the same results on its C, x64 and ir backends.

Question: does an unannotated `let` whose initializer is an annotated named
constant adapt at each use like a literal, or does it have that constant's
type?

# A type parameter whose argument is a reference variable

```honk
struct S { y: i64 }
struct W<T> { v: T }
fn same<T>(a: T) -> W<T> { return W { v: a }; }
var s = S { y: 1 };
let r: S& = s;
let c = same(r);
let l = W { v: r };
s.y = 2;
print(f"{c.v.y} {l.v.y}");
```

honki prints `1 1`: `T` is `S`, so `c.v` and `l.v` are copies. honkc prints
`2 2`: `T` is `S&`, so both refer to `s`. With `&r` in both places, each
prints `2 2`.

What the text says near this:

- `docs/design/language/07.7-generics-and-monomorphization.md` (§7.7): "Type
  arguments are inferred from argument types at the call site". It does not
  say whether the argument type of `r` is `S&` or `S`.
- `docs/design/language/03.8-references.md` (§3.8): "in value contexts, a
  reference behaves as its pointee (reads, arithmetic, `==` comparisons,
  by-value argument passing, and formatting". "When variable types are
  inferred (`let x = r;`), fixed-size references decay to a copy of the
  pointee". An explicit `&lvalue` initializer "infers a reference type".
- `docs/design/language/04.1-values-and-passing.md` (§4.1) copies the
  pointee for "an untyped parameter". It does not name a parameter or field
  written `T`.

`tests/lifetimes/return_call_ref_result_summary_ok.honk` passes an explicit
`&p` to `fn id_gen<T>(x: T) -> T` and returns the result as a `Node&`. No
test found passes a reference variable without the `&`, and none found does
either in a struct literal.

Question: where a call argument or a struct literal's field value is a
reference variable and only it decides `T`, is `T` the reference type or the
type it refers to?

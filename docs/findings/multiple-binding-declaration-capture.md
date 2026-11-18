# Declaration captures on multiple bindings

`docs/design/language/14.1-statements-and-expressions.md` §14.1 permits
`declcap?` before an `identlist`, so the grammar admits:

```honk
let<T> a, b = 1, true;
let z: T = a;
```

`docs/design/language/04.4-assignability.md` §4.4 defines `<T>` as binding
`T` to `x`'s unified type, and `<'a>` as binding `'a` to `x`'s lifetime,
using single-variable examples. It separately defines a shared `: T`
annotation on multiple names, but does not define a shared capture.

Here `a` and `b` have different types. The contract does not choose whether
`T` denotes the first binding's type, requires a common unified type for all
bindings, or makes a capture on multiple names invalid. Likewise, a shared
lifetime capture does not specify which binding's lifetime it names or
whether all bindings must have the same lifetime. The grammar also permits
a capture before a destructuring pattern, leaving the captured subject
unspecified there.

Specify the captured subject and any compatibility requirement, or restrict
the grammar to the binding forms for which the single-variable rule applies.
The single-name `var<T> y = 42` in
`tests/typing/local_decl_infer_and_capture.honk` does not require choosing
among these meanings.

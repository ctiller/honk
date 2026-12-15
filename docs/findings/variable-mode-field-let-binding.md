# Does an un-annotated `let` of a struct with a variable-mode ADT field bind it by reference?

What the spec says:

* `docs/design/language/01-core-concepts.md` §1.1: "An ordinary compound type's class is the max over its parts (fixed < variable < resizable)".
* `docs/design/language/03.5-algebraic-data-types.md` §3.5: a variable-mode ADT (`x: Shape..`) is of the variable class.
* `docs/design/language/03.8-references.md` §3.8: "When variable types are inferred (`let x = r;`), fixed-size references decay to a copy of the pointee, whereas non-fixed lvalues bind by reference."

So a struct with an `E..` field is variable class, and `let y = s;` binds `s` by reference.

What honki does: `honki/check/array.honk` `non_fixed` counts arrays that are not fixed and root structs, but not variable-mode ADTs. So a struct whose only non-fixed part is an `E..` field is treated as fixed, and `let y = s;` copies it:

```honk
enum E { A { x: i64 }, B }
struct S { k: i64, e: E.. }
program main() -> i64 / { Stdio, Foreign } {
    var s = S { k: 1, e: E.A { x: 2 } };
    let y = s;
    s.k = 5;
    return y.k;   // honki: 1; with `e: i64[]` in place of `e: E..`, honki: 5
}
import os;
```

Adding the `E..` case to `non_fixed` makes this exit 5. It also turns 9 accepted programs into errors such as "v is not fixed-size and is not copied implicitly (§4.1)". Each of those passes an `E..` value by value or dispatches on one: `tests/codegen/adt_adaptation`, `dispatch_evaluation_order`, `fieldless_variant_values`, `pad_only_layouts`, `recursive_dispatch_fixed_variant`, `temporary_stack_base`, `tests/coverage/cga_dispatch_large_variant`, `tests/errors_tc/cycle_dispatch_case_by_value`, `resizable_adt_dispatch_value`. The tests treat a variable-mode ADT as copyable by value; §1.1 and §3.5 make it non-fixed.

Question: is a variable-mode ADT (and a struct holding one) non-fixed for §3.8's binding rule and §4.1's "not copied implicitly" rule? If it is non-fixed for one rule and not the other, which text says so?

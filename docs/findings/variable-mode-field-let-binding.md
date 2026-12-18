# Does an un-annotated `let` of a struct with a variable-mode ADT field bind it by reference?

What the spec says (`docs/design/language/`):

* §1.1 (`01-core-concepts.md`): "An ordinary compound type's class is the max over its parts (fixed < variable < resizable)".
* §3.5 (`03.5-algebraic-data-types.md`): a variable-mode ADT (`x: Shape..`) is of the variable class (resizable with a resizable tail).
* §3.8 (`03.8-references.md`): "When variable types are inferred (`let x = r;`), fixed-size references decay to a copy of the pointee, whereas non-fixed lvalues bind by reference."

What honki does: `honki/check/array.honk:51` `non_fixed` counts arrays that are not fixed and root structs, but not variable-mode ADTs. So a struct whose only non-fixed part is an `E..` field is treated as fixed, and `let y = s;` copies it:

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

Adding the `E..` case to `non_fixed` makes this exit 5. It also turns 9 accepted tests into errors like "v is not fixed-size and is not copied implicitly (§4.1)". Each passes or dispatches on an `E..` value: `tests/codegen/` adt_adaptation, dispatch_evaluation_order, fieldless_variant_values, pad_only_layouts, recursive_dispatch_fixed_variant, temporary_stack_base; `tests/coverage/cga_dispatch_large_variant.honk`; `tests/errors_tc/` cycle_dispatch_case_by_value, resizable_adt_dispatch_value. honki's `has_var_enum` (`array.honk:533`) already counts `E..` as variable elsewhere.

The image producer (`verify/correspond_ref_mem.honk`) binds a §8.1 binder of a payload holding `E..` in place but copies `let y = s;` as honki does, so it depends on the answer too.

Question: is a variable-mode ADT (and a struct holding one) non-fixed for §3.8's binding rule and §4.1's "not copied implicitly" rule? If for one rule only, which text says so?

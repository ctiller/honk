# A generic capability instantiation reached through a callee is not bounded by the caller's written row

No case covers this. Found while fixing
`tests/effects/generic_row_bounds_instance_reject.honk`.

`docs/design/03-effects-and-lowering.md` §3.1: "A written row bounds its
function: every capability the function uses and does not handle appears
in it." and "Other functions infer their row from the members and callees
they invoke ... A call to an overloaded name has the row of the overload it
resolves to." `docs/design/language/07.7-generics-and-monomorphization.md`:
"A generic function body is specialized and typechecked independently for
each unique tuple of: Concrete type arguments ... capability handlers".

```honk
import os;
capability Count<T> { fn get() -> i64; }
fn helper() -> i64 / { Count<i64> } { Count<i64>::get() }
fn read<T>() -> i64 / { Count<T> } { helper() }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    with Count<i64> { fn get() { 7 } } {
        with Count<bool> { fn get() { 9 } } {
            print(f"{read<bool>()}");
        }
    }
}
```

`read<bool>`'s row is `{ Count<bool> }`; its body calls `helper`, whose row
is `{ Count<i64> }`, so `read<bool>` uses `Count<i64>` without naming it.
By the text above this is rejected (at the call of `helper`). honk0 and
honkc both accept it and print 7: the row check before typechecking
(honk0 `lower_effects/bounds.rs`, honkc `le/le_bounds.honk`) compares
capabilities by name only, and the instantiation check added at
typechecking (honk0 `typecheck/calls_resolve.rs` `row_admits`, honkc
`tc/tc_calls_resolve.honk`) judges only a member call (`Count<i64>::get()`,
`Count::get()`) whose installation lies outside the function, not a call of
a function whose own row carries the instantiation.

Writing the use directly (`fn read<T>() -> i64 / { Count<T> } {
Count<i64>::get() }`) is rejected by both, as the case expects.

Options: judge, for each call of a function copy bound to installations
outside the caller, the bound installations' substituted capability
arguments against the caller's written row (as `row_admits` does for member
calls); or carry instantiated rows through the row inference before
typechecking. A case would pin either.

# A generic capability instantiation reached through a callee escapes the caller's written row

No case covers this (found beside
`tests/effects/generic_row_bounds_instance_reject.honk`).

Effects §3.1: "A written row bounds its function: every capability the
function uses and does not handle appears in it." and "Other functions
infer their row from the members and callees they invoke". Language §7.7:
a generic body is "specialized and typechecked independently" per type
arguments and handlers.

```honk
import os;
capability Count<T> { fn get() -> i64; }
fn helper() -> i64 / { Count<i64> } { Count<i64>::get() }
fn read<T>() -> i64 / { Count<T> } { helper() }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    with Count<i64> { fn get() { 7 } } {
        with Count<bool> { fn get() { 9 } } { print(f"{read<bool>()}"); }
    }
}
```

`read<bool>`'s row is `{ Count<bool> }`, yet through `helper` it uses
`Count<i64>`. honk0 and honkc both accept it and print 7: the row check
before typechecking compares capabilities by name, and the typecheck
instantiation check (honk0 `typecheck/handler_captures.rs` `row_admits`,
honkc `tc/tc_handler_captures.honk`) judges only member calls
(`Count<i64>::get()`), which both reject when written in `read` directly.

Options: judge a call of a handler copy bound outside the caller by the
bound installations' substituted arguments against the caller's written
row; or carry instantiated rows through row inference. A case would pin
the diagnostic.

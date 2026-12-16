# Does a declared type exempt a slice variable from the same-depth rebinding rule?

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Rebinding and loops):

> Rebinding with `.=`, or with `=` on a slice variable, whose view it
> replaces, declared type or not, is permitted only within the same root
> or to a root at the same scope depth

```honk
var a: i64[>..] = [1, 2, 3];
{
    var b: i64[>..] = [4, 5];
    var s: i64[:] = b[0..2];
    s = a[0..3];
    print(f"{s}");
}
```

`a` is declared in the block around `b`'s, so the two roots lie at
different depths. `a` outlives `s`, so nothing here reads ended storage.

* honki rejects the assignment, as the text says.
* honkc and honk0 accept it, and reject it when `s` is declared without
  its type (`var s = b[0..2];`). honk0's exception came in with 69ee95725
  (`crates/honk0/src/typecheck/flow_assign.rs`, `declared_slice`) and was
  ported to `honkc/tc/tc_flow_assign_rebind.honk`. Neither the commit nor
  the comment gives a reason. `tests/errors_tc/slice_retarget_depth.honk`
  covers only a variable without a declared type.

The words "or with `=` on a slice variable, whose view it replaces,
declared type or not" entered the text with e6d1b4f3b. That commit wrote in
its questions' recommended picks and recorded them as rulings; this one
(Q45 in the question list at commit 3c18b6e, since deleted) had no recorded
answer. Before that commit the sentence covered only `.=`.

Question: does a declared slice type exempt a variable from the same-depth
rule, so that `s = a[0..3]` above is valid, or is it rejected like the
variable without one?

# Branches of one enum in different modes: fixed or variable mode?

`docs/design/language/06.4-control-expressions.md` (§6.4) rule 4:
"Same-variant branches stay that variant
(`Shape.Circle`) unless usage requires the parent ADT; different-variant
branches widen to fixed-mode `Enum` when all variants are fixed-size and
no usage needs variable mode, else `Enum..` (§8.2)."
`docs/design/language/08-adts-in-use.md` (§8.2) says the
minimum shape "widens to `Shape..` when a variable-size variant, an `&`
payload binder, or a `Shape..` consumer requires variable mode".

Neither text covers a branch that is already the variable-mode enum,
such as a call returning `Sh..`, joined with a fixed-mode `Sh` or a
variant of it, where every variant of `Sh` is fixed-size:

```honk
fn vx(k: i64) -> Sh.. { ... }
fn fx(k: i64) -> Sh { ... }
var a = if k > 0 { vx(k) } else { fx(k) };
setf(a);   // fn setf(s: Sh&)
```

honki gives the join fixed-mode `Sh` and accepts `setf(a)`. honkc
(`adt_branch_join` in `honkc/tc/tc_exprs_fit_bounds.honk`) gives it `Sh..`
because one branch is variable mode, and rejects the call with "cannot
pass Sh..& as Sh&".

Question: when every variant is fixed-size and one branch is the
variable-mode enum, does the join take fixed-mode `Enum` or `Enum..`?

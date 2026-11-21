# Verdicts on a `var` reference declared without a value that no case pins

`honki/check/stmt.honk` (`check_var_names`, through `bind_unset_ref` in
`honki/check/rebind.honk`) now binds `var r: T&;` as a reference its
first `.=` binds, and `honki/check/dflow.honk` judges its
reads, writes through it (`r.f = x`, `r = x`) and nested-function reads
as uses (language §4.4 definite assignment, §3.8 rebinding, §7.5, §9.2:
it commits to its first binding's root). Only
`tests/errors_tc/nested_fn_reused_unassigned.honk` pins one verdict.
With `cells`, `other` reference parameters to `Cell[>..]` and
`struct Cell { v: i64 }`, honki now accepts (`honki run` prints the
value shown):

* `var r: Cell&; r .= cells[0]; print(f"{r.v}");` (5);
* `if c { r .= cells[0]; } else { r .= other[0]; }` then a read (5);
* `r .= cells[0]; r .= other[0]; r.v = 42;` (writes `other[0]`);

and rejects, at the read, with "variable r may be used before it is
assigned": a read after `if c { r .= cells[0]; }`, after
`for i in 0..2 { r .= cells[i]; }`, or with no binding; `r.v = 42;` or
`r = cells[0];` before any binding; and a nested function's read of
`r` at a call where it may be unbound. `let r: T&;`, and a `.=` of `r`
in a nested function or block, stay "does not define this yet". Each
needs an ok case under `tests/typing/` or a reject case under
`tests/errors_tc/`.

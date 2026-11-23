# Acceptance case missing for flow-insensitive root union across an early-returning branch

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`) specifies
flow-insensitive root union per variable, including stores in an `if`/`match`
branch that exits early via `return`:

```honk
if c { x.link .= b; return N { v: 0.0, link: null }; }
return x;
```

Both `honk0` and `honkc` already reject `return x;` (`returning a reference
rooted in b, which dies with this function (§9.2)`), but no acceptance case
under `tests/errors_tc/` pins this form. Add a reject case under
`tests/errors_tc/`.

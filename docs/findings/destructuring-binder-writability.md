# honki allows writes through `if let` and pattern `for` copied binders

Language §6.4 (`docs/design/language/06.4-control-expressions.md`), §6.5
(`docs/design/language/06.5-for.md`), and §4.4
(`docs/design/language/04.4-assignability.md`) specify that copied binders in
`if let`, `guard let`, and by-value `for P` are read-only like by-value
`match` and `for x` binders.

`honki/syntax/parse_pat.honk` currently declares each such binder a `let`,
leaving its contents mutable, so `honki` accepts:

```honk
if let Shape.Dot { at } = s { at.x = 9; }
for L { p } in ls { p.x = 5; }
```

Fix `honki` (and verify `honk0`/`honkc`) to reject writes through copied `if
let`, `guard let`, and `for P` binders, and add reject cases under
`tests/errors_tc/`.

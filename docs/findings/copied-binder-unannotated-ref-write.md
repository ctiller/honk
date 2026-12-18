# `honki` allows writing through an unannotated `&` reference to a by-value copied binder

`docs/design/language/04.4-assignability.md` §4.4,
`docs/design/language/06.4-control-expressions.md` §6.4, and
`docs/design/language/06.5-for.md` §6.5 specify that by-value binders in
`match`, `for`, `if let`, `guard let`, and pattern `for P` are read-only.

In `honki/check/places.honk:158`, `ref_of_read_only` checks only
`read_only_path(g, a, u.expr)` for `Unary BitAnd` and omits
`binder_view(g, a, u.expr) || match_copy(g, a, u.expr)` (unlike
`honki/check/roslot.honk:223` and `honki/check/constness.honk:495`). As a
result, `honki/check/stmt.honk:676` does not mark an unannotated `let r = &x;`
reference as read-only when `x` is a by-value copied binder.

Evidence: `honki check` exits `0` on all of:
- `if let Shape.Dot { at } = s { let r = &at; r.x = 9; }`
- `for L { p } in ls { let r = &p; r.x = 5; }`
- `match s { Shape.Dot d => { let r = &d; r.at.x = 9; }, Shape.None => {} }`
- `for l in ls { let r = &l; r.p.x = 5; }`

Fix: include `binder_view(g, a, u.expr) || match_copy(g, a, u.expr)` in
`ref_of_read_only` in `honki/check/places.honk` (and add reject cases under
`tests/errors_tc/`).

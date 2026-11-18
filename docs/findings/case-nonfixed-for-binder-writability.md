# Whether a `for x` binder of a non-fixed element is a read-only origin

`docs/design/language/09.5-writability.md` makes views taken directly into
"by-value `for`/`match` binders" read-only.
`docs/design/language/09.6-borrow-rights.md` calls the `for x in a` form
by-value even when "a non-fixed element binds `x` by reference", and
`docs/design/language/06.5-for.md` says "mutation requires `&x`". Read
together, these make `put(r)` (with `put` writing its `u8[:]` parameter)
and `var w: u8[:] = r; w[0] = 66;` errors in a `for r in rows` loop over
`rows: u8[][>..]`. But `tests/typing/for_nonfixed_binder_pass.honk` and
`tests/typing/for_nonfixed_binder_view.honk` expect both to run and write the
element, as `tests/storage/for_binds_variable_class.honk` writes `v.b`
through such a binder. Their reading is that a binder bound by reference
is no copy, so it is not one of §9.5's by-value binders.

Options: say in §9.5 and §6.5 that only a copied (fixed-size) element's
binder is read-only and needs `&x` to be written (the cases stand), or
that every `for x` binder is (the three cases become rejections).

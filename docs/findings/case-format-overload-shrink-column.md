# shrink_temporary_growonly_format_overload's column lands on `]`

`tests/errors_tc/shrink_temporary_growonly_format_overload.honk` expects
its error at 22:30. Line 22 is
`    print(f"{use(Store::g()[0], f"{T { k: 1 }}")}");`, and column 30 is
the `]` closing `Store::g()[0]`, not the token the message names: that
is the call of `format` the inner interpolated literal runs (§3.7), at
22:33; honki reports 22:33, naming the array `g` where the case says
`Store.g`.

Fix: the case's column becomes the token its message names (33 for the
literal, or 18 for `Store::g()[0]`), per `docs/rules/review.md`'s worker
prompt ("a rejection's line and column land on the token its message
names").

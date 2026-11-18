# honki lets `x[..]` of a by-value for binder be written

`docs/design/language/09.5-writability.md` lists `x[..]` taken directly
into a by-value `for` binder as a read-only origin. `honki/check/roslot.honk`'s
`binder_view` catches `take(x)` and `var w: u8[:] = r.name;`
but not the slice form:

* `fn take(s: i64[:]) { s[0] = 1; }` with `for x in arr { take(x[..]); }`
  (`arr: i64[3][>..]`) is accepted;
* `for x in arr { var w: i64[:] = x[..]; w[0] = 9; }` is accepted;
* `for r in rows { put(r.name[..]); }` (`name: u8[..8]`, `put` writing its
  `u8[:]` parameter) is accepted.

The non-slice forms of each are rejected. Fix: judge a `Slice` of a
binder place as `binder_view` judges the place itself.
Same section: views into a by-value `match` binder are read-only origins
too, and `match e { A v => { var w: u8[:] = v.r.name; w[0] = 66; }, .. }`
is accepted (also on main).

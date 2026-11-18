# honki records stores into a parameter's storage only for direct pushes

`docs/design/language/09.6-borrow-rights.md` keeps storage behind a
reference parameter live until the function returns, so a later shrink of
a stored reference's target is an error. With
`fn run(s: 'a excl S&, q: 'a excl i64[>..]&)`, honki (`honki/check/roots.honk`
`param_holder`) rejects `s.refs.push(q[0]); q.clear();` but accepts:

* `s.r .= q[0]; q.clear(); q.push(77);` (`struct S { r: i64? }`): honki
  then prints 77 through `s.r` in the caller;
* `put(s, q[0]); q.clear(); q.push(77);` with
  `fn put(s: 'a S&, x: 'a i64&) { s.refs.push(x); }`: honki prints 77
  through `s.refs[0]`;
* `let t .= s.refs; t.push(q[0]); q.clear();`.

Fix: put `.=` rebindings, callee summaries and stores through a local
reference into the parameter's record; add a rejection case for each.

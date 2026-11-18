# honki loses a store made in a nested if, and keeps one across match arms

`honki/check/roots.honk` (`join_roots`) records a branch's stores only past
the paths that make them, but two shapes disagree with
`docs/design/language/05.1-grow-only-arrays.md` rule 4:

* Lost: honki accepts and runs, printing 99 through a dangling reference:
  ```honk
  fn local(q: excl i64[>..]&, c: bool) -> i64 {
      var refs: (i64&)[>..] = [];
      if c { if q.len > 1 { refs.push(q[0]); } }
      q.clear();
      q.push(99);
      return refs[0];
  }
  ```
  (called `local(excl four, true)`; the same with q a local of `main`).
  A single-level `if` with the store is rejected.
* Kept: `match e { A => { refs.push(q[0]); }, B => { q.clear(); } }`
  followed by `return refs.len;` is rejected at the clear, though no path
  stores into q before it, as `tests/lifetimes/store_other_branch_shrink.honk`
  accepts for the `if` form.

Fix: join store records through nested branches and match arms; add a
rejection case for the first and an ok case for the second.

# Whether a reference merged from a sibling field and another variable may refer into the shrunk tail

`tests/lifetimes/sibling_field_ref_shrink.honk` expects `ok` for

```honk
struct S { n: i64, v: i64[>..] }
...
    var q = &m;
    if s.v.len > 1 { q .= &s.n; }
    s.v.clear();
    print(f"{r} {q}");
```

reasoning that `q` names `m` or `s.n`, and neither refers into the elements
the clear frees (§5.1 rule 4, sibling fields) nor overlaps `s.v` (§9.6,
disjoint siblings).

Spec sections checked:

* §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`), Merged
  values: "values from multiple paths (... `.=` rebindings ...) take the
  union of candidate roots. A merged value is exact only when every non-null
  path names the same exact root". So `q` is inexact after the `if`.
* §9.2, opening: "A reference or slice *may refer into* its exact root's
  storage and, through an inexact root, any storage that could hold its
  pointee (§9.5) and whose scope contains the root's." `q`'s pointee is
  `i64`; `s.v`'s elements hold `i64`, in `s`'s scope, which contains the
  scope of `s.n` and of `m`. Read this way, `q` may refer into `s.v`, and
  the clear is an error under §5.1 rule 3.
* §9.2 also lists "field projection" among five shapes "not yet specified
  (... a later revision specifies them from `honk0`'s evidence)".
* §5.1 rule 4 (`docs/design/language/05.1-grow-only-arrays.md`): "references
  to sibling fields (`w.path.clear()` on `struct Walk { start: Cell&, ...
  path: Pos[>..] }`) do not refer into the shrunk elements". This speaks of
  a reference known to name a sibling field, not of an inexact one.

What each implementation does: honk0 and honkc accept `r = &s.n` (exact)
and reject `q` at 20:5, "cannot clear s while q is still used: it may hold a
reference or slice into it (§5.1)", treating the merged root as inexact.

Options: a merge of exact roots keeps each alternative's identity (an
inexact merge of exact candidates may refer only into those candidates, so
`q` names `m` or `s.n` and the case stands); or §9.2's inexact rule applies
to merged values as written, and the case becomes a reject case.

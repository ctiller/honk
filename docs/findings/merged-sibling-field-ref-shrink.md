# Whether a reference merged from a sibling field and another variable may refer into the shrunk tail

`tests/lifetimes/sibling_field_ref_shrink.honk` expects `ok` for

```honk
struct S { n: i64, v: i64[>..] }
    var q = &m;
    if s.v.len > 1 { q .= &s.n; }
    s.v.clear();
    print(f"{r} {q}");
```

reasoning that `q` names `m` or `s.n`, neither in the freed elements (§5.1
rule 4) nor overlapping `s.v` (§9.6 disjoint siblings).

Spec checked (`docs/design/language/09.2-roots-and-depth-check.md`):

* Merged values: `.=` rebindings "take the union of candidate roots. A
  merged value is exact only when every non-null path names the same exact
  root". So `q` is inexact.
* Opening: a reference "may refer into its exact root's storage and,
  through an inexact root, any storage that could hold its pointee (§9.5)
  and whose scope contains the root's". `s.v`'s elements hold `i64` in
  `s`'s scope, so `q` may refer into them and the clear breaks §5.1 rule 3.
* "field projection" is one of five shapes "not yet specified".
* §5.1 rule 4's sibling-field exemption speaks of a reference known to name
  a sibling field, not an inexact one.

honk0 and honkc accept `r = &s.n` (exact) and reject at 20:5: "cannot clear
s while q is still used: it may hold a reference or slice into it (§5.1)".

Options: an inexact merge of exact candidates may refer only into those
candidates (the case stands); or §9.2's inexact rule applies to merged
values as written (the case becomes a reject case).

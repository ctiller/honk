# What a destructuring pattern must cover

`docs/design/language/04.4-assignability.md` shows `let Point { x: px, .. } = pt;`,
`let [r, g, b] = color;` and `let [head, ..tail] = xs;`, and
`docs/design/language/14.1-statements-and-expressions.md` gives the grammar,
but no text says:

* whether a struct or variant pattern without `..` must name every field
  (`let Point { x } = pt;`: error, or the rest ignored);
* what an array pattern of another length than a fixed array is (error or
  check), what one over a slice or non-fixed array does when the lengths
  differ (a run-time check, which one, or no such pattern);
* what `..tail` binds (a slice view, a copy, which array type) and what a
  bare `..` matches (none or more elements);
* whether a pattern may bind one name twice or name one field twice.

`honki/check/destructure.honk` reports each as not defined yet. Options:
state each rule in §4.4 (e.g. all fields unless `..`; a fixed array's
length exactly; `..tail` a slice of the rest), then add cases.

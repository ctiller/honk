# What a destructuring binder holds

`docs/design/language/04.1-values-and-passing.md` copies fixed-size
copyable values into a variable, so `let Point { x, y } = pt;` binds copies.
For the other parts `docs/design/language/04.4-assignability.md` and
`docs/design/language/14.1-statements-and-expressions.md` are silent:

* a part that is not fixed-size (`let Holder { xs, .. } = h;`): bound by
  reference as an un-annotated `let` would be, or an error;
* a linear part (§9.8): moved out, leaving the rest of the value, or an
  error; and whether the destructured value is then consumed;
* a reference or optional part, a generic instance's parts;
* `let P { .. } .= e;`, `let P { .. };` (the grammar allows both), and
  `for &P { x, y } in ps` (are `x`, `y` references into the element?).

`honki/check/destructure.honk` defines destructuring of plain data only
(fixed-size, no references, resources, index types or generic instances)
and reports the rest as not defined yet. Options: one rule (each binder is
declared as `let b = v.f;` would be), or a list of the allowed part types.

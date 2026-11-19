# Destructuring points the specification and the cases leave open

`docs/design/language/04.4-assignability.md` ("Destructuring"),
`docs/design/language/06.4-control-expressions.md` (`if let`, `guard let`),
`docs/design/language/06.5-for.md` and the grammar in
`docs/design/language/14.1-statements-and-expressions.md` give the forms;
`tests/syntax/destructuring_*.honk` cover the ones they show. honk0 and
honkc now rewrite a pattern into declarations (or assignments) of each
binder from a path into the value (`x = v.f`, `a = v[0]`,
`tail = v[1..^0]`, an element after `..` as `v[v.len - k]`), and a variant
pattern of `if let` / `guard let` into a `match` with a `_` arm. These
points are not settled by spec text or a case, and the implementations do
nothing particular for them:

* The type name a pattern writes (`Point` in `let Point { x, y } = q;`) is
  not checked against the value's type: any value with fields `x` and `y`
  binds. Is a pattern nominal (an error when `q` is not a `Point`)?
* An array pattern without `..` over an array or slice of another length
  (`let [a, b] = xs;` with `xs.len == 3`): an error for a fixed array
  (compile time), a runtime check for a slice, or the leading elements?
* A variant pattern nested inside another pattern of an `if let`
  (`if let Opt.Some { v: Inner.A { x } } = o`): only the outer variant is
  matched; the inner one is read as a payload field access. Is a nested
  variant refutable there, and in `let` (where `let Opt.Some { v } = o;`
  with `o: Opt` is rejected only as a field access on an enum)?
* `if let` with a struct or array pattern (irrefutable) and an `else`: the
  `else` is never taken; is it an error?
* The destructured value of a declaration is copied into a temporary when
  it is not a plain name; a non-fixed-size value there is then "not copied
  implicitly". Does a pattern bind such a value's parts by reference?

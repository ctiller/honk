# honki gives an unannotated binding of a loaded link the link's relative type

`docs/design/language/03.9-relative-references.md` (§3.9): "Loading or
indexing/iterating a slice of relative storage yields a plain `T&` or
`T?`", and relative references live only in storage, annotated variables
included. With `struct Node { first: Node&<u32>?, key: i64 }` and
`n: Node&`, `var c = n.first; let zz: i64 = c;` is reported by
`honki check` as "expected a value of type i64, got Node&<u32>?": the
unannotated `c` takes the field's relative type, not `Node?`
(`honki/check/stmt.honk`, `check_var_names`, the unannotated branch).

No case's verdict was seen to depend on it. A program whose verdict
differs needs an acceptance case.

Fix: type an unannotated binding of a relative reference or optional
value as the plain one (`T&` or `T?`), as the load yields.

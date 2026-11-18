# A reference to a self-relative value passed to an untyped parameter is a copy

`tests/storage/relative_copy_forms.honk` (lines 77 and 79) calls
`fn left_item(t)` with `root` (bound `let root .= build(...)`) and with
`build(more, 9, 1)` (a `TreeNode&` result), expecting both to bind by
reference. `TreeNode` holds self-relative links.

`docs/design/language/04.1-values-and-passing.md` binds an lvalue by
reference at an untyped parameter only when it is non-fixed; "At an
untyped destination, a reference to a *fixed* value is still written `&x`
(... `f(&n)` into an untyped parameter)", and "A reference to a
fixed-size value (`&x` included) is copied as its pointee there, as it is
wherever a reference meets a value (§3.8)". `TreeNode` is fixed-size, so
both arguments are copies, which
`docs/design/language/03.9-relative-references.md` makes an error
("by-value arguments"). `honki check` reports, at 77:49: `copying a value
of type TreeNode, which contains self-relative references, is not
supported; construct it in place`.

Fix: write `left_item(&root)` and pass the result through a reference
binding (`let t .= build(more, 9, 1); left_item(&t)`), or drop the
"untyped parameter" claim from the case's comment.

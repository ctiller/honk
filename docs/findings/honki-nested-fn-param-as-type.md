# honki accepts an enclosing function's parameter used as a type in a nested function

`docs/design/language/11.1-modules-and-globals.md` (Scopes) puts a nested
function's scopes inside its enclosing function's parameters (§7.5), and
makes using a value as a type an error. `honki/check/typeargs.honk`
(`written_apart`) skips the "is a variable, not a type" check whenever the
local and the type name lie in different declarations, which a nested
function's own declaration always is.

Evidence (honki built from this change): with `struct P { x: i64 }`,

    fn outer(P: i64) -> i64 { fn inner(q: P) -> i64 { q.x } P }

and the same with `let q: P = P { x: 4 };` in `inner`'s body, are both
accepted (main's honki accepts them too); `honk0` rejects the body form
"P is a variable, not a type". The signature form was rejected by honki
before `written_apart` was added.

Fix: treat only a declaration instantiated from outside (a generic
signature or struct resolved at a caller) as written apart, not one
lexically nested in the local's function.

# honki accepts shrinking an initializer's array while a reference into it is used

`honki/check/globals.honk` checks a global initializer without the shrink
judgment a function body gets (`docs/design/language/05.2-grow-shrink-arrays.md`,
`docs/design/language/07.5-nested-functions.md` Rights). `honki check`
accepts both of these, and `honki run` prints 3, reading a popped element:

* `let g: i64 = { var xs: i64[>..<] = [1, 2, 3]; let r = &xs[2]; xs.pop(); let v: i64 = r; v };`
* `let g: i64 = { var xs: i64[>..<] = [1, 2, 3]; fn h() { xs.pop(); } let r = &xs[2]; h(); r };`

honk0 and honkc reject both ("cannot pop xs while r ... is still used",
"cannot call h: it shrinks xs while r is still used"); so does honki for
the second written as a `fn` body. `init_capture_ok` admits the second
because the captured local's type holds no reference, whatever the
function stores. No case covers either.

Fix: judge an initializer's shrinks against its live references as a
function body's, with a reject case for each form.

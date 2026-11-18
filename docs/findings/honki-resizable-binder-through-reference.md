# honki binds a resizable payload by reference through a reference field

`docs/design/language/08-adts-in-use.md` (§8.1): "Matching a resizable ADT
likewise provides by-value binding only, since whole assignment can replace
its variant (§4.4)." `honki/check/patterns.honk` (`var_owned`) judges a
scrutinee in a `var` local or a writable reference local
(`tests/errors_tc/resizable_binder_through_reference.honk`), not one
reached through a reference field.

With `enum E { One, Many { xs: i64[>..] } }`, `struct H { r: E..& }` and
`fn f(h: H) { match h.r { Many &m => { h.r = E.One; print(f"{m.xs.len}"); }, One => {} } }`
called on a `var e: E..` holding `Many`, `honki run` prints `0` (main's
honki too); honk0 rejects at 3:31 ("cannot bind the payload of resizable E
by reference").

Fix: judge every scrutinee a whole assignment can reach, writable
references on the path included; exempt only what §4.4 keeps from whole
assignment (see `docs/findings/resizable-match-let-scrutinee.md`).

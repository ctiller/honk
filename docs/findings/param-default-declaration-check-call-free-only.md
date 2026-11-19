# honk0 and honkc check only call-free parameter defaults at the declaration

`docs/design/language/07.1-declarations-and-generics.md` ("Default
parameter values"): "A default on a non-generic function is typechecked
against the parameter's type at the declaration (whether or not a call
omits it) and at each call that omits it". `tests/errors_tc/param_default_mistyped.honk`
(`fn f(a: i64 = true)`, every call passing `a`) pins the declaration check
for a literal.

honk0 (`check_decl_defaults`, typecheck/roots_unreached.rs) and honkc
(`check_decl_defaults`, tc/tc_roots_exemplars.honk) check a default at the
declaration only when it is built of literals, names, operators, casts,
fields, indices and array literals. A default that calls (or constructs a
struct, whose field defaults may call) is checked only at the calls that
omit it, because their checker resolves such a call in the context of a
call site: a capability member (`v: const u8[:] = St::bs()[0].name[..]` in
`tests/errors_tc/shrink_global_default_view.honk`), a `return … from` a
handler, a cycle through defaults
(`tests/errors_tc/field_default_param_default.honk`). So
`fn f(a: i64 = g())` with `g` returning `bool` and no call omitting `a` is
accepted.

No case covers a mistyped default that calls and that no call omits. If
the spec means every default, the cases needed: such a default rejected at
the declaration ("expected a value of type i64, got bool"), and one naming
a capability member of a capability the function's row does not name
(what the declaration check reports there is not stated).

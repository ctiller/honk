# Reference expansion rejects local named constants

`docs/design/language/03.1-scalars.md` §3.1 makes an unmutated local `let`
with a constant initializer a named constant; §6.5 of
`docs/design/language/06.5-for.md` permits named constants in expansion
sources. `honki/check/constfor.honk` instead rejects every local source
name after integer binder evaluation fails.

An invented program with `let A = 2.5 * 4.0;` inside `program main`, followed
by `const for <C> in [A] { print(f"{C}"); }`, exits 1 with "const for source A
names a local variable, not a constant" on both main and the binary-expression
repair. It should print `10.0` and exit 0 when its program declares `Stdio`
and `Foreign` and imports `os`.

Recognize local named constants using their initializers and the specification's
whole-function mutation restriction; retain rejection of mutated locals.

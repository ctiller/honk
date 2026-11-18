# `C<T>::m` contradicts the type-argument disambiguation rule

`docs/design/language/14.1-statements-and-expressions.md`
(Disambiguation) commits `f<` to type arguments only before `(`, `{`,
`.ident {`, or in `const for` iterators, "otherwise `<` is comparison".
`docs/design/language/14-grammar.md` (`qname`) and
`docs/design/03-effects-and-lowering.md` §3.1 (`Emit<i64>::count()`)
require `C<T>::m`, where `>` is followed by `::`.

The readings part on `print(f"{f(a < b, c > ::d)}")` with a global `d`
and `fn f(x: bool, y: bool) -> i64`: `honkc` prints `1`, as `honki` did
before `honki/syntax/parse_primary.honk` committed to type arguments
before `::ident`; `honki` now rejects it (`wrong number of arguments`).

Options: add `::ident` to the rule's list; add only `::ident (`; or
commit only where the name before `<` is a capability.

# Missing program rows mask two rejection cases

`tests/errors_tc/block_implicit_it_reject.honk:13` declares `program main`
without a row. `docs/design/language/11.3-programs.md` §11.3 requires every
program to write its row. Both compilers therefore reject parsing before the
case can test its promised typecheck rejection of implicit `it` (§7.6).

`tests/errors/const_decl_reject.honk:12` also omits its program's row. Both
compilers report that error rather than the expected `const` declaration
error at line 11. This case has an unrelated invalid declaration in addition
to the syntax its oracle targets.

Give both programs an explicit empty row (`/ {}`), then review their original
rejection claims and positions. Do not allow row omission to reach a later
phase or prescribe which unrelated parse error a compiler must report first.

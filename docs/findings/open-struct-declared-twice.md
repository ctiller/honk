# Whether one struct may be demanded by two open declarations is unstated

`docs/design/language/11.1-modules-and-globals.md` §11.1 makes two
declarations of one name in one scope an error unless both are
functions; `docs/design/04-proofs-and-lean-kernel.md` §4.1 and
`docs/design/04.4-demands-and-evidence.md` §4.4 let an open struct be
completed by the concrete struct of its name, but say nothing of a second
open declaration of it (two demand files of one namespace, say).

Evidence: `honki/check/demands.honk` (`complete_struct`) completes each
open declaration with the one concrete struct, so
`struct S { x: i64, .. }` written twice beside `struct S { x: i64 }` runs
(`S { x: 1 }` prints 1), where two bodiless `fn f(x: i64) -> i64;` are
"does not define this yet".

Options: (a) a second open declaration is a duplicate, an error by §11.1;
(b) allowed, the concrete struct owing the union of their fields;
(c) allowed only when they are written alike.

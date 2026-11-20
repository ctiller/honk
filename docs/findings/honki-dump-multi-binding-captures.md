# Syntax dump drops captures on bindings after the first

`honki/syntax/parse_stmt.honk` parses `<T>`, `<'a>`, or `<T, 'a>` before each
name in a multi-binding declaration (e.g. `let <'a> x, <'b> y = f();`),
recording every binding's captures in `a.vcaps`. `honki/syntax/dump_expr.honk`
(`put_decl_kind_caps`) only emits captures for `names[0]`, dropping captures on
subsequent bindings.

`hparse::roundtrips` (`honki/demand/parser.honk`) returns `false` on
`fn g() { let <'a> x, <'b> y = f(); }` (`vcaps` 4 -> 2, dumps
`let<'a> x, y = f();`) and `fn g() { let x, <'b> y = f(); }` (`vcaps` 2 -> 0,
dumps `let x, y = f();`).

Fix: emit each binding's captures immediately before that binding's name when
printing `v.names` in `honki/syntax/dump_expr.honk`.

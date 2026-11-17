# Reference syntax dump does not compile

`honki/syntax/dump_expr.honk`'s `put_expr` omits the `Quant` variant declared
in `honki/demand/ast.honk`, so the dump and round-trip contract in
`honki/demand/parser.honk` cannot be exercised.

Reproduction: in a temporary copy, add a file under `honki/` importing
`syntax.parser` and `syntax.dump`, parse `"fn f() {}"` with
`hparse::parse_file`, then call `hparse::dump` on the resulting module.
`honkc obligations` exits 1 at `honki/syntax/dump_expr.honk:256:5`:
`match does not cover variant Expr.Quant`.

Add quantifier printing and a round-trip case covering its binders and body.

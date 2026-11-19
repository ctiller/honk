# The syntax dump drops lifetime labels, captures and relations

`honki/demand/parser.honk` says `dump` prints a module "so it parses to the
same tree". Given `honki/syntax/parser_evidence.honk`'s snippet 24,
`fn l(b: 'a excl u8[>..]&, o: 'b V&) requires 'a >= 'b; { var<'c> x = 1; }`,
`hparse::dump` prints

```honk
fn l(b: excl u8[>..]&, o: V&)
    requires true;
{
    var x = 1;
}
```

a different tree: the labels `'a` `'b`, the capture `<'c>` and the relation
are gone (`'a disjoint 'b` likewise). `dump_roundtrip` checks only that
the dump's dump is the same text, so it holds, and the snippet cannot fail
on what it adds.

Fix: print a type's label, a declaration's captures and a `requires`
relation of the lifetime algebra; and state the round trip as the tree
(or the first dump equal to the source's normal form), so a lost node fails.

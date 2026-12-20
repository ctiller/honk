# `honki` cannot check `honkc`'s source

The work this finding first stated, `honki` running `honkc` on its own source
to the bootstrap's byte-identical fixed point, is superseded: what is to be
shown is that `honkc` interprets every program as `honki` does, stated as
demands in [`verify/demand/correspond.honk`](../../verify/demand/correspond.honk)
(targets §5.3), fuzzed first and then proved a layer at a time, with `honki`
(`honki/honki.honk`) as the reference for what a program means
([`docs/design/05-reference-semantics.md`](../design/05-reference-semantics.md)).

What remains true: `honki check honkc/main.honk` (built from main at
37d110874) stops after 3.5 s and 300 MB at its first form:

    honkc/demand/lexer.honk:18:1: honki does not define this yet: a demand
    whose parameter types honki cannot match to its implementation's

So `honki` cannot yet check the evidence of those demands, which imports
`honkc`'s passes; `honkc` checks it and `honkc generate-fuzzers` fuzzes it.
How much more of `honkc`'s source `honki` does not define is unknown.

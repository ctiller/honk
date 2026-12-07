# `honki` cannot run `honkc` on its own source

Outstanding work: `honki` running `honkc/main.honk` on `honkc/main.honk`
must pass, and the program it produces must be byte-identical to the one
`honkc` produces when it compiles itself (the bootstrap's fixed point) and to
the one the `honk0`-built `honkc` produces. All three are then the same
compiler, with `honki` (`honki/honki.honk`) as the reference for what that
compiler means ([`docs/design/05-reference-semantics.md`](../design/05-reference-semantics.md)).

Today `honki check honkc/main.honk` (built from main at 37d110874) stops after
3.5 s and 300 MB at its first form:

    honkc/demand/lexer.honk:18:1: honki does not define this yet: a demand
    whose parameter types honki cannot match to its implementation's

Nothing after that point has been tried, so how much more of `honkc`'s source
`honki` does not define, and how long and how much memory a run takes, are
unknown.

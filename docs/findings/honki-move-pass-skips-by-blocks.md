# `honki` move tracking skips `by` blocks across `use` witnesses and local tracked bindings

`docs/design/04-proofs-and-lean-kernel.md` §4.1 and `docs/design/05-reference-semantics.md` §5.1 require linear `tracked` values (exec or ghost) to obey `docs/design/language/09.8-linear-resources.md` resource-flow rules without duplication or unconsumed drop. `honki/check/quants.honk` (`check_use`) calls `consume` on a `use e;` witness and `honki/check/moves_flow.honk` handles `Use` in `mwalk`, yet `move_pass` (`honki/check/moves.honk`, `honki/check/call.honk`) never walks `by` blocks (`fd.evid`, `Assert.evid`, `ProofBy.evid`, or statement evidence in `honki/check/evscope.honk`).

Observed on `honki` with `tracked struct Tok { v: i64 }`:

* `proof p() exists x: Tok, y: Tok, x.v == y.v by { let t = Tok { v: 1 }; use t; use t; };` is accepted (`honki check` exits 0) despite moving `t` twice, and an unused `let t = Tok { v: 1 };` in `by` is dropped without error.
* `proof p(t: Tok) exists x: Tok, x.v == t.v by { use t; };` is rejected with `tracked value t of type Tok is dropped without discharging`, whereas `honkc` and `honk0` accept it.

Fix: run resource-flow checking over `by` blocks under ghost scoping rules.

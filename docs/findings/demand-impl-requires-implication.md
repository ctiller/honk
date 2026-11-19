# How an implementation's requires is judged implied by its demand's

`docs/design/04.4-demands-and-evidence.md` §4.4: "An implementation
`requires` not implied by the demand's is a compile error"; the case
`tests/proofs/demand_impl_requires_reject.honk` covers a demand with no
`requires` and an implementation adding `requires x > 0`.

The spec does not say how "implied" is decided: by the prover (and at
which tier, and whether `--admit` assumes it), or as written. honki
(`honki/check/demands.honk`, `requires_match`) accepts an implementation
`requires` written identically to one of the demand's, rejects one when
the demand has none, and reports any other pairing as not supported yet.
honk0 and honkc (`crates/honk0/src/erase_proofs/demand_sigs.rs`,
`honkc/front/erase_demands.honk`) reject only an implementation `requires`
beside a demand with none, and accept every other pairing. So both
`honk0 check` and `honkc check` exit 0 on

```
fn f(x: i64) -> i64 requires x > 0;
fn f(x: i64) -> i64 requires x > 5; { return x; }
program main(args: const u8[:][:]) / {} {
}
```

where `x > 0` does not imply `x > 5`, and they would reject
`requires true` beside a demand with none, which every demand implies. No
case covers a demand and an implementation that both state a `requires`.

Options: implication judged by the prover as an obligation (with its
position, tier and `--admit` behavior placed); or judged as written (an
implementation `requires` must restate one of the demand's), with the
spec saying so; either with a case for a differing pair.

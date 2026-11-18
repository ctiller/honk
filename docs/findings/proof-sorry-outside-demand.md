# Whether a proof outside a demand file may use sorry is unstated

`tests/proofs/demand_sorry_reject.honk` expects `proof(x: i64) x + 0 == x
by { sorry("not proved yet"); }`, in a file no other imports, to be
rejected with "demand cannot be discharged with sorry". But
`docs/design/04.4-demands-and-evidence.md` §4.4 forbids `sorry` only in
`proof` demands (`>= fuzz`), and a demand is what a demand file declares
for implementation files to import; nothing makes every `proof`
declaration a demand.

Evidence: `honki check` accepts the case.

Options: (a) every `proof` declaration is a demand, and §4.4 says so;
(b) only a demand file's `proof`s are, and the case imports one.

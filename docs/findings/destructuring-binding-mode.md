# honki leaves non-plain destructuring binding modes unimplemented

Language §4.4 (`docs/design/language/04.4-assignability.md`) and §6.5
(`docs/design/language/06.5-for.md`) specify that each destructuring binder
follows ordinary `let`/`var` rules: fixed-size copyable parts copy, non-fixed
parts bind by reference, linear parts move out (consuming the destructured
value per §9.8), reference/optional/generic parts keep their types and roots,
`let P { .. };` and `let P { .. } .= e;` are compile errors, and `for &P`
binds parts by reference into the element.

`honki/check/destructure.honk` currently defines plain fixed-size data only
and reports the rest as not defined yet. Implement the full §4.4/§6.5 binding
modes in `honki` (and verify `honk0`/`honkc`) and add acceptance cases.

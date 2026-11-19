# honki copies a limited array block branch joined as a slice instead of viewing it

`honki/run/eval.honk` (`eval`) evaluates a limited array branch joined as
a slice that is not a place (an `if` branch `{ name }`, a block arm) and
retypes the value as the slice: a copy, not a view. Language §6.4 rule 7
(`docs/design/language/06.4-control-expressions.md`) makes array branches
whole-array views, and §9.6 lets the owner write while a read view is
live. With `var name: u8[..8] = "local";`,
`let s = match args.len { 0 => "none", _ => name }; let t = match args.len
{ 0 => "none", _ => { name } }; name[0] = 'L'; print(f"{s} {t}");` must
print `Local Local`; honki prints `Local local`.
`if c { let z = 1; name } else { "none" }` copies likewise, also as an
argument whose callee writes the array.

Fix: view the place a branch's tail names (through blocks, `if`, `match`),
as the bare-place path does; add the program as an ok case.

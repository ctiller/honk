# honki verdicts on a literal-assigned local's width no case pins

Each needs an acceptance case under `tests/`. `honki/check/pending.honk`
(`lit_width`) gives `var x;` or `let x;`, first assigned an integer
literal, the one integer type its typed `let`/`var` initializers demand
when every other token of its name in its block is such an initializer
or `x = <integer literal>;`
(`docs/design/language/04.4-assignability.md`: unconstrained literals adapt
to the width usage demands). main rejected each of these with "expected a
value of type u8, got i64".

Accepted:
1. `var x; x = 1; x = 2; let y: u8 = x;` (prints 2), and with the two
   assignments in `if true { ... } else { ... }` branches (prints 1).
2. `var x; x = 1; for i in 0..2 { let y: u8 = x; ... }` and
   `var x; x = 1; fn g() -> u8 { let y: u8 = x; y }`.
3. `var x; x = 1; let y: u8 = x; x = 255; let z: u8 = x;` (prints 1 255),
   and `var x; x = 1; var y: u16 = x; y += 65000;` (prints 65001).

Rejected at another place than main:
4. `var x; x = 300; let y: u8 = x;` and `var x; x = 1; x = 300; ...`:
   "constant 300 does not fit u8" at the literal.
5. `let x; x = 1; let y: u8 = x; x = 2;`: "cannot assign to let x, which
   may be assigned already" at the second assignment.

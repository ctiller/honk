# honki disqualifies unmutated local constants

`docs/design/language/03.1-scalars.md` §3.1: "with `x: u8` and
`let Z = 300;`, `x / Z` is a compile error". `honki/check/nonneg.honk`'s
`let_only_read` keeps a let a named constant only when every name spelled
as it later in its function is a whitelisted value read, so a by-value
call argument or a shadowing binding's use disqualifies it. `honki`
accepts (main too):

* `let z = 300; let q = id(z); ... x / z` with `fn id(v: i64) -> i64`
  (by value, nothing mutates `z`);
* `let z = 300; if c { let z = 5; let y = z.bump(); } ... x / z` (only
  the shadowing `z` is written);
* `let z = 300; fn inner(q: u8) -> i64 { q / z }` (a nested function's
  use does not adapt);

and rejects `let n = 3; let q = id(n); let a: i64[n] = [1, 2, 3];`
("array size n names a local variable"), which §3.1 allows.

Fix: judge each use by the declaration it resolves to, and a call
argument by the resolved callee's parameter.

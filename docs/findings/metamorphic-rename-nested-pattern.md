# metamorphic rename misses a stdlib pattern nested in another pattern

`field_names` in `honki/tools/metamorphic.py` decides whether a brace body
is a pattern only for the braces it keeps, after skipping a brace whose
type is declared in the file. A stdlib-type pattern nested inside such a
brace, or inside an array pattern, is then not seen as a pattern, so its
shorthand binder is renamed as if it were a positional name.

Input:

```
import std;
struct w { a: rng }
fn get(x: w) -> u64 { let w { a: rng { s } } = x; return s; }
fn f(s: u64) -> u64 { return s + 1; }
```

The original passes `honki check`; the rename rewrite fails it at 3:43
with "struct rng has no field s_zq", a difference the tool makes.
`let [rng { s }] = x;` is missed the same way (`field_names` returns
nothing for it).

Fix: decide pattern position for every brace before the skip for types
declared in the file, and treat an array destructure (`[`, `]`) as a
pattern parent.

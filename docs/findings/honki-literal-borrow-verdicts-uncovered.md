# honki verdicts on float literal parameters and handler borrows that no case pins

Each program needs an acceptance case under `tests/`.

1. Accepted, printing `[1.0000001, -1.0000001] [0.1]`: `fill(fs,
   1.0000000596046448, 1); fill(fs, -1.0000000596046448, 1); fill(ds,
   0.1, 1);` with `fn fill<A, T>(xs: A&, v: T, n: i64) { for i in n {
   xs.push(v); } }`, `fs: f32[>..]`, `ds: f64[>..]` (main: "expected a
   value of type f32, got f64").
   `docs/design/language/07.7-generics-and-monomorphization.md` (§7.7):
   a literal alone binding a type variable is a literal parameter that
   adapts where it is used; §6.3: a float literal rounds to `f32` once,
   from its text.

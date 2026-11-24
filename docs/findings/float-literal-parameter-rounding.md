# Acceptance cases for source-text rounding of float literal parameters are missing

Language §7.7 (`docs/design/language/07.7-generics-and-monomorphization.md`)
specifies that a float literal parameter rounds at each `f32` use from the
literal's source text (as a direct literal in §6.3, never through `f64`).

No acceptance case under `tests/` yet pins this: with
`fn fill<A, T>(xs: A&, v: T, n: i64) { for i in n { xs.push(v); } }` and
`fs: f32[>..]`, `fill(fs, 1.0000000596046448, 1); fill(fs,
-1.0000000596046448, 1);` must print `[1.0000001, -1.0000001]`, and
`twice(fs, 1.0000000596046448)` must print `[2.0000002]` (`honki` already
matches; `honkc` currently prints `[1.0, -1.0]` / `[2.0]`). Add an ok case
under `tests/` pinning these values (acceptance without rounding values is
covered by `tests/typing/float_literal_param_adapt_ok.honk`).

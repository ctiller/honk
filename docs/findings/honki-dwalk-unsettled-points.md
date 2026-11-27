# `honki` `dwalk` / atomic `wrapping_add` gaps against settled §4.4, §9.3, §11.1

Settled spec rules:
* `docs/design/language/11.1-modules-and-globals.md` (§11.1): signed atomics
  provide `wrapping_add(v)` (`add` is unavailable on signed atomics; unsigned
  keeps `add`).
* `docs/design/language/09.3-runtime-checks.md` (§9.3): initializing a
  limited-array or relative-reference local can perform `Check::capacity` /
  `Check::convert`.
* `docs/design/language/04.4-assignability.md` (§4.4): a `Check` proven safe by
  §10.5 (such as `arr[1]` on `i64[3]`) is not an unwinding point for definite
  assignment.

Evidence:
* `honki/check/dpoints.honk` does not record `Check` points on limited-array or
  relative-reference local initializers and treats `arr[1]` on `i64[3]` as an
  unwinding point for definite assignment.
* `honki`, `honk0`, and `honkc` still expose `add` instead of `wrapping_add` on
  signed atomics.

Fix: switch signed atomics to `wrapping_add` (rejecting `add` on signed
atomics), treat limited-array/relative-ref local init as a Check point in
`honki/check/dpoints.honk`, and exclude §10.5 proven-safe checks from
definite-assignment unwinding points, with cases for each.
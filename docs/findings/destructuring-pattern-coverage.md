# honki leaves destructuring pattern coverage rules unimplemented

Language §4.4 (`docs/design/language/04.4-assignability.md`) specifies:
* a struct or variant pattern without `..` must name every field;
* naming a field twice or binding an identifier twice in one pattern is a
  compile error;
* over a fixed array `T[k]`, a pattern without `..` must have length `k` and
  one with `..` at most `k` (compile error otherwise);
* over a slice or non-fixed array, length is checked at run time with
  `Check::index` (§9.3; `len == n` without `..`, `len >= n` with `..`);
* `..tail` binds a slice view of the remaining elements (preserving read-only
  provenance, §9.5), and bare `..` ignores zero or more elements.

`honki/check/destructure.honk` currently reports these as not defined yet.
Implement them in `honki` (and verify `honk0`/`honkc`) and add cases.

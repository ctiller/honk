# Reference checker lacks `const append` and format-hook right checks

`docs/design/language/09.6-borrow-rights.md` and `docs/design/language/14-grammar.md`
define the `const append` borrow right (`const append T&`, growing a resizable
array without modifying existing elements), and `docs/design/language/03.7-strings.md`
requires a `format` hook's `out` parameter to be `u8[>..]&`, `const append u8[>..]&`,
or `append u8[>..]&` (for an `extern fn`, `const append` or `append`).

* `honki/syntax/parse_types.honk:141-155` and `honki/check/rights.honk` reject
  `const append T&` (`a type takes one right, not const and append (§14)`).
* `honki/check/formats.honk:24` accepts any `u8[>..]&` reference (including
  `const u8[>..]&` and write-only `extern fn format(out: u8[>..]&, v: T)`) as a
  formatting hook.

Update `honki/syntax/parse_types.honk`, `honki/check/rights.honk`, and
`honki/check/formats.honk` to parse and check `const append` and reject
`const u8[>..]&` or write-only `extern fn` `out` parameters on `format` hooks.

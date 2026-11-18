# Whether `return f()` may drop results a function does not declare

`docs/design/language/07.1-declarations-and-generics.md` (Multiple
return values) says that in single-value contexts "only the first return
value is retained", and that "`return f()`, or a tail expression `f()`,
forwards all return values of `f`, adapting them to declared types". It
does not say whether a function declaring one result may `return f()`
of an `f` with two.

Evidence: with `fn plain() -> i64, bool { return 4, true; }`,
`fn one() -> i64 { return plain(); }` prints `4` under `honki` (the
first, `honki/check/stmt.honk`) and is rejected by `honkc` ("returning 2
value(s), function one has 1"); the tail form `fn one() -> i64 { plain() }`
prints `4` under both. A capability member's call behaves as `plain()`
does under `honki`.

Options: a return is a single-value context when its function declares
one result (keep the first), or forwarding requires as many results as
the function declares (an error).

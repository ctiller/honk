# honki's store summaries treat copies as parameters

`honki/check/storesum.honk` (about lines 119-135) lets a local stand for
the parameters its initializer names, so it rejects
`fn keep(out: Holder&, h: Holder) -> i64 { var tmp = out; tmp.bytes =
h.bytes; tmp.bytes.len }` called with a view of a callee's own array, the
same with `var tmp = same(out)`, a `var out` shadowing the parameter, and
a caller's later `a.pop()`; `tmp` is a copy (language §3.8), and main's
honki, honk0 and honkc print `2 0`. Fix: a copy or a shadowing
declaration is not the parameter.

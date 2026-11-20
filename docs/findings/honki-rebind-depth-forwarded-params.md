# honki does not judge a parameter-to-parameter rebinding through a forwarding call

`docs/design/language/09.2-roots-and-depth-check.md` (rebinding and
loops): rebinding with `.=` is permitted only within the same root or to
a root at the same scope depth. honki judges `var r: N& = a; r .= b;`
inside `keep(h, a, b)` at each call of `keep`
(`tests/errors_tc/spec_depth_rebind.honk`), but a call giving `keep`
its caller's own two parameters is not judged, nor passed on to that
caller's calls: with `fn mid(h, a: N&, b: N&) { keep(h, a, b); }`,
`inner` calling `mid(h, x, y)` (`x` its parameter, `y` its local) is
accepted (`honki/check/indexing.honk`, `rebind_requirements`).

Fix: record such a call as the caller's own requirement and judge it at
the caller's calls, with a rejection case for the forwarded program.

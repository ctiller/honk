# honki's store summaries miss views not written as slice parameters

`honki/check/storesum.honk`'s `slice_param` matches only a written `T[:]`:
with `type Hs = Holder[:]`, `fn f(outs: Hs, h: Holder) { let v = outs;
v[0].bytes = h.bytes; }` and the caller's later `a.pop()` are accepted,
which honk0 and honkc reject (§5.1, §9.2); so are stores through a
by-value `Outer { hs: Holder[:] }`, through `let v = o.hs` for `o:
Outer&`, and through a slice-returning `id(outs)`. Fix: judge a
destination by its type viewing the parameter's storage, not by syntax.

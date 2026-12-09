# A bare `unwind` is accepted in a region whose result is not `()`

`docs/design/03-effects-and-lowering.md` §3.1 allows a bare `unwind` only
"when the region's result is `()`". `honki` accepts:

```honk
let v: i64 = with Abort { effect abort(msg) { unwind } } { if args.len > 5 { abort("x"); } 5 };
```

and prints 5. `honki/check/stmt.honk` (`Unwind`) checks a bare `unwind`
against nothing, though the region's type, here `i64`, is known. When the
abort is taken (`args.len < 5`), `honki` crashes: "index -1 out of
bounds" at `honki/run/effects.honk:95`. `honkc` and `honk0` reject the
program ("expected a value of type i64, got void").

Fix: reject a bare `unwind` in a region whose result type is not `()`, with
a rejection case and this program's `unwind 0` form as its counterpart.

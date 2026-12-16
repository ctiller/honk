# Roots of a call result's field, read through a `match` binder

```honk
enum E { A { s: const i64[:] }, B { n: i64 } }
fn e(o: i64[>..]&) -> E { return E.B { n: 1 }; }
...
match e(o) { A x => { t = x.s; }, _ => {}, }
o.clear();
print(f"{t[0]}");
```

`e` never returns a view of `o`, and never returns `A`. honki accepts the
`clear`: it takes the result's roots from what `e`'s returns give, and they
give none.

What the text says near this:

- `docs/design/language/09.2-roots-and-depth-check.md` (§9.2): "A reference
  field of a call result (`callee(args...).r`) unites the roots of all
  compatible reference/slice arguments (direct or nested) and globals (§9.5)."
  This goes by the arguments' types, not by the callee's returns, and would
  root `x.s` at `o`. The form it names is a field read directly off the call.
- The same section, Value copying: "copying a value by value preserves its
  internal references' original roots." `docs/design/language/08-adts-in-use.md`
  (§8): "`Circle c =>` binds the payload *by value*: a copy". Neither says what
  the original roots of a call's result are when its returns give none.

The same question arises for `let r = e2(o); t = r.s;` where `e2` returns a
struct whose view field is always a string literal.

Question: is a field of a call's result that is read through a `match` binder
or a local rooted at every compatible argument, as `callee(args...).r` is, or
only at what the callee's returns give it?

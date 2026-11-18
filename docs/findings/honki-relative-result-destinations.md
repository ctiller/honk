# honki rejects results built in destinations it does not trace

`honki/check/relresult.honk` (`note_rel_call`) treats a call whose result
holds a relative link as built in storage of its own unless a `push`,
assignment, literal field, resize fill or the function's result takes it
directly. These valid programs (`honkc` prints `2`) are rejected with "a
relative reference must point within the same root as its location":

```honk
fn via(first: Node&, id: i64) -> Node { become make(first, id); }   // §7.12
xs.push(via(xs[0], 3));
xs.push(if c { make(xs[0], 4) } else { make(xs[0], 5) });   // §4.3
xs.append([make(xs[0], 4)]);
```

(`make(first, id)` returns `Node { id: id, next: first }`.) `main`
rejects them the same way. `become`'s operand is the function's result
(`docs/design/language/07.12-tail-calls.md`); an `if`'s branch is built
where the `if` is (`docs/design/language/04.3-in-place-construction.md`);
whether an appended literal's elements are built in place is not stated
(§3.9 lists "non-literal `append`" as a copy). Fix: trace the destination
through `become`, branches and appended literals, or abstain there.

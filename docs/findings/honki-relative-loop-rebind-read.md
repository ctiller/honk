# honki accepts a relative link read before a loop rebinds its reference

`docs/design/language/09.2-roots-and-depth-check.md` (rebinding and loops):
a read before a rebinding in a loop observes both roots. `honki` judges a
relative link from such a reference by its first binding's root alone, in
a direct store (`honki/check/relref.honk`, `rel_root`) and in a call's
result (`honki/check/relresult.honk`, `several_roots` sees no second root):

```honk
struct Node { id: i64, next: Node&<u32>? }
fn make(first: Node&, id: i64) -> Node { Node { id: id, next: first } }
// xs, ys: Node[>..]
var r .= xs[0];
for i in 2 { xs.push(make(r, 2)); r .= ys[0]; }
for i in 2 { xs.push(Node { id: 2, next: r }); r .= ys[0]; }
```

Each loop alone: `honki run` prints `2 9` (a link from `xs` into `ys`);
`honkc` rejects at `make` or at the link. The same with `while`. A rebinding
before the read (`r .= ys[0]; xs.push(make(r, 2));`) is rejected.

Fix: judge a read in a loop body under the roots later iterations give
the reference, abstaining or requiring each.

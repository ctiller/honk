# honki misses a callee's store between two fields of a struct parameter forwarded to another callee

`honki/check/clsstore.honk` judges a function storing, through a field
of its struct reference parameter, a value made from another field of
it. Forwarding both fields to a second function is not judged:

```honk
struct Link { next: Link&<u32>?, value: i64 }
struct Ast { text: u8[>..]&, nodes: Link[>..]&, words: append (u8&)[>..]& }
fn run2(t: u8[>..]&, w: (u8&)[>..]&) { w.push(t[0]); }
fn run(s: Ast&) { run2(s.text, s.words); }
```

with `prepare(nodes, words)` building `var ast = Ast { text: text, nodes:
nodes, words: words }` in an inner block over an inner `var text: u8[>..]
= ['a']`, calling `run(ast)` there and returning `words[0]` after the
block: `honki check` accepts it, on main too, and `honki run` prints
`97` read through a reference into `text` after its block ended.
Language §9.2 Store (`docs/design/language/09.2-roots-and-depth-check.md`)
rejects it: `text` does not outlive `words` (as in
`tests/errors_tc/class_store_view_outlived.honk`, where `run` pushes
directly). A reject case is needed.

Fix: carry a callee's store from one parameter into another, when the
caller gives both from fields of one struct parameter, as that
parameter's store between its fields.

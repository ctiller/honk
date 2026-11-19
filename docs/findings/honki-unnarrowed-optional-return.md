# honki lets an un-narrowed optional local return a function's own storage

`docs/design/language/09.2-roots-and-depth-check.md` (Return): "a
returned reference's root (and any reference held inside a returned
value) must be visible to the caller ... on every return path". With
`struct Node { v: i64, next: Node&? }`, main's honki accepts both:

```honk
fn mk() -> Node? {
    var leaf = Node { v: 1, next: null };
    let loc = Node { v: 2, next: leaf };
    var c: Node? = loc;
    return c;
}
fn mr() -> Node&? {
    var loc = Node { v: 2, next: null };
    var c: Node&? = loc;
    return c;
}
```

and `honki run` of a `main` that reads the result (`n.v`, and
`n.next`'s `v`, after `guard`) ends "honki: stuck". With `guard c else
{ return null; }` before `return c;` honki rejects each: "returning a
reference rooted in c, which dies with this function"
(`honki/check/roots.honk`); `return loc;` is rejected the same way
("rooted in loc"). honkc rejects both un-narrowed
forms at the `return`: "returning a reference rooted in loc, which dies
with this function (§9.2)".

Needed: the honki fix (judge the roots an optional local holds at
`return`, narrowed or not), and reject cases under `tests/errors_tc/`
for both forms, none of which exists.

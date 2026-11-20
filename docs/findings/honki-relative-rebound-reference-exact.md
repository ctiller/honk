# honki takes a rebound reference as exact at its new root

`docs/design/language/09.2-roots-and-depth-check.md` (Rebinding and
loops): rebinding a reference to a root at the same scope depth leaves
it "inexact across distinct roots", and storing into a relative
reference needs an exact root (§9.2, §3.9). honki reads `p` after
`p .= b` as rooted at `b` alone (`honki/check/rebind.honk` replaces the
root), so it accepts a link judged through it:

```honk
struct Node { id: i64, me: Node&<u32>, next: Node&<u32>? }
fn linked(first: Node&, id: i64) -> Node { Node { id: id, me: self, next: first } }
// in main:
var a: Node[>..] = [];
var b: Node[>..] = [];
var p .= a;
p .= b;
let first .= p.push(Node { id: 1, me: self });
b.push(linked(first, 2));
```

`honki check` accepts it and `honki run` runs it, on main as well; `honkc` rejects at 10:12 (the
`linked` call, with the program's `import std;` first and the `main`
header on line 4). With `a.push(linked(first, 2))` instead, both reject.
`honki-relative-loop-rebind-read.md` covers a rebinding later in a loop;
this one precedes the read. A branch's rebinding is accepted the same
way: `var n: Node& = a[1]; if args.len > 3 { n .= b[0]; } a[0].next .= n;`
(`Node` with `next: Node&<u32>?`).

Fix: keep both roots of a reference rebound at the same depth, so a
relative judgment through it abstains or requires each; a reject case
of this shape as its artifact.

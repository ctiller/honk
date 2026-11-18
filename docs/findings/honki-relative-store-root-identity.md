# honki accepts a stored link whose root only looks like its location's

`honki/check/relref.honk` (`rel_root`) accepts a link when its root and its
location's have the same depth and name. That identifies neither a root
honki does not know (a block's captured local and a captured array both
read as depth 0, name -2) nor a root struct component, which `owner`
(`honki/check/roots.honk`) names by its field alone. Both programs are
accepted (`honki run` prints) though each link leaves its root
(`docs/design/language/03.9-relative-references.md`, §3.4); `honkc` rejects
them at the link:

```honk
// xs, ys: Node[>..]; first .= xs[0]; each<{F}>(n) calls F(i) n times
each(1) { i => ys.push(Node { id: 2, next: first }); };
// root struct S { a: Node[>..] = [], b: Node[>..] = [] }; var t, s: S
s.a.push(Node { id: 2, next: t.a[0] });
```

`main` behaves the same. Fix: judge a direct store's link and location
as `honki/check/relresult.honk` judges a result's (`node_term`: a captured
local as its home's, a component by the local or parameter its path
names), abstaining where neither is known.

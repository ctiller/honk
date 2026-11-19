# honki accepts returning a builtin push's result into a local

`docs/design/language/09.1-outlives-rule.md` forbids a reference
outliving the variable that owns its target, and §9.2 (Return) requires
a returned reference's root to be visible to the caller. A builtin
array's `push` returns a reference to the new element (§3.3). `honki
check` accepts both of these, which `honkc` rejects (3:5 "rooted in a",
4:5 "rooted in q.items"):

```honk
fn bad() -> i64& {
    var a: i64[>..] = [];
    return a.push(5);
}
```

```honk
import slot_pool;
fn bad() -> i64& {
    var q = slot_pool<i64> {};
    return q.items.push(5);
}
```

No acceptance case rejects either form. Fix: reject both, with a reject
case of each shape as its artifact.

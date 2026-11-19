# No case pins returning a builtin push's result into a local

`docs/design/language/09.1-outlives-rule.md` forbids a reference
outliving the variable that owns its target, and §9.2 (Return) requires
a returned reference's root to be visible to the caller. A builtin
array's `push` returns a reference to the new element (§3.3). `honki
check` rejects both of these, as `honkc` does: the first at 3:5,
"returning a reference rooted in a", the second at 4:5, "rooted in
items" (`honkc`: "rooted in q.items"), a returned value of reference
type being judged by its root (`honki/check/call.honk`, `want_ref`):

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

No acceptance case rejects either form: each needs a reject case under
`tests/errors_tc/`, and the second's root name is to be settled with it.

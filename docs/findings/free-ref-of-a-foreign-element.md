# Whether `free_ref` of another array's element is an error or a run-time Check

```honk
import slot_pool;
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var p: slot_pool<i64> = slot_pool<i64> {};
    var other: i64[>..] = [];
    other.push(5);
    p.free_ref(other[0]);
}
import os;
```

`stdlib/slot_pool.honk` has
`free(pool, pool.items.index_of(value) by runtime_check());`.

What the text says: `docs/design/language/03.3-the-array-family.md`
(§3.3) checks `index_of`'s containment "at run time unless §10.5's
provenance analysis proves active containment; a failed check performs
`Check::range(-1, 0, a.len)`".
`docs/design/language/10-compilation-model.md` (§10.5) says "any unproved
check requires `by`". `docs/design/language/09.2-roots-and-depth-check.md`
(§9.2) requires exactness only for "eliding `.index_of` / `.range_index`
checks". Read together, a reference `free_ref` cannot prove rooted at
`pool.items` is checked when it runs, and here fails with Check::range.

`tests/coverage/tcf_free_ref_foreign.honk` expects the program above to be
rejected while type checking (19:5, ".index_of needs a reference rooted at
the array itself (§3.3); this one is other[0], which free_ref takes as a
parameter, from any root"). Its counterpart is
`tests/stdlib/stdlib_slot_pool_named_free.honk`. The test was written
before `by runtime_check()` was put on that `index_of`.

honki on main rejects it as the test expects. On branch
honki-index-of-runtime-check, which accepts an `index_of` that
`runtime_check()` covers, it is accepted. When run, it fails with
Check::range.

Question: is `p.free_ref(other[0])` an error at compile time, or a
Check::range when it runs?

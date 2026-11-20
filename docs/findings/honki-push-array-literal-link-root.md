# honki accepts a fixed array literal of foreign self-relative links passed directly to `.push(...)`

`docs/design/language/03.9-relative-references.md` §3.9 requires every
self-relative link stored in a root owner to point inside that same root.

In `honki/check/literals.honk`, `g.link_lit` is set for struct fields in
`walk_inits` and `var` initializers in `honki/check/stmt.honk`, but not for
an `ArrayLit` passed directly to `.push(...)` (or `.append(...)`):

```honk
var pool: ((Cell&<u16>?)[1])[>..] = [];
pool.push([other[0]]);
```

`honki check` and `honki run` accept this program (exit 0), while `honk0`
rejects it.

Fix: propagate `link_lit` / destination root when checking an `ArrayLit`
argument to `.push(...)` and `.append(...)`, and add a rejection case.

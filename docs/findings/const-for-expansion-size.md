# How large a `const for` expansion may grow

```honk
const for <A> in [0, 1, 2, 3, 4, 5, 6, 7] {
    const for <B> in [0, 1, 2, 3, 4, 5, 6, 7] {
        const for <C> in [0, 1, 2, 3, 4, 5, 6, 7] {
            ...   // each level multiplies the copies
        }
    }
}
```

What the text says: `docs/design/language/06.5-for.md` (§6.5): "`const for`
unrolls an AST fragment at compile time once per entry of a statically
known collection", and "Fragments expand as separate statement scopes,
struct initializer fields, or `match` arms before subsequent semantic
checks". Nested `const for`s multiply: d levels of k entries write k^d
copies of the innermost fragment. The text states no bound on the size
of an expansion, nor how a program whose expansion an implementation
cannot hold is classified.

`honki/unroll.honk` stops at its own limits, a written-out text past 16
MB (`MAX_TEXT`) or still changing after 256 rounds (`MAX_TEXTS`), and
reports such a program as not defined. Without a limit, an expansion
grows until the process runs out of memory, which gives no outcome.

Question: does the language bound the size of a `const for` expansion
(and if so, is a program past the bound a compile error), or is any
bound an implementation's, and if so, what outcome does a program past
it have?

# honki misses read-only `return` of a reference from an optional-returning function

Language §9.5 (`docs/design/language/09.5-writability.md`): return constness
matches the returned expression, and is read-only if any return path is
read-only.

In `honki/check/stmt.honk`, a `return v;` statement inside a function whose
declared return type is `P?` (`TK.Opt`) calls `note_ro_return(g, a, v)` when `v`
is already `TK.Opt`, but omits `note_ro_return(g, a, v)` on the preceding branch
where `v` is a non-optional reference (`g.types[settle(g, t)].k != TK.Opt`):

```honk
fn get_opt(p: const P&) -> P? { return p; }
```

`get_opt` is never added to `g.ro_ret`, so `let o = get_opt(c); if o != null { o.x = 3; }`
on `c: const P` is accepted by `honki` and mutates `c` (printing `3`), whereas
`honkc check` rejects `o.x = 3` ("cannot assign through this path").

Fix: call `note_ro_return(g, a, v)` on the non-optional reference `return`
branch for `TK.Opt` in `honki/check/stmt.honk`.

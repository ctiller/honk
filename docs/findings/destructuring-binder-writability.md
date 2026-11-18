# Whether `if let` and pattern `for` binders may be written through

`docs/design/language/06.5-for.md` makes a by-value `for` element a copy
that `x.f = 1` may not write, and `docs/design/language/08-adts-in-use.md`
a by-value match binder "a copy that cannot be written to"; §6.4's
`if let`/`guard let` and §6.5's destructured element are silent.
`honki/syntax/parse_pat.honk` declares each such binder a `let`, whose
contents §4.4 leaves mutable, so `honki run` accepts

```honk
if let Shape.Dot { at } = s { at.x = 9; }
for L { p } in ls { p.x = 5; }
```

and rejects `match s { Dot d => { d.at.x = 9; }, ... }` ("cannot assign to
immutable binding d") and `for l in ls { l.p.x = 5; }`.

Options: these binders are read-only copies like the binder they stand
for (§8, §6.5), or writable locals as a `let` pattern's are; state it in
§6.4 and §6.5, and until then honki reports such a write as not defined
yet.

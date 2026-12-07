# Compound assignment into a refined destination has no evidence

`docs/design/05.2-demands-through-honki.md` records a refinement of an
assignment's destination and spec conversions for `op=`, `++`, and `--`.
`docs/design/04.8-evidence-scope.md` gives statement evidence only an
assignment's or `++`/`--`'s arithmetic, and no expression's value is stored,
so no expression evidence applies:

```honk
var x: i64 where it < 10 = 0;
x++;⚠️      // which evidence covers storing x + 1 into i64 where it < 10?
```

Options: statement evidence also covers converting the statement's computed
result to its destination; or such conversions take automation only.

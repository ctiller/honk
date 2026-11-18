# honki places destructuring-assignment errors at the `;`

`docs/rules/testing.md` puts a rejection's line and column on the token
its message names. `honki/syntax/parse_pat.honk` (`parse_assign_pattern`,
`emit_binders`) positions each binder's assignment at the statement's
`;`, so `honki run` reports

```honk
let x = 5;
Point { x, .. } = p;      // 6:24, the `;`: cannot assign to let x
Point { x: zz, .. } = q;  // the `;`: unknown variable: zz
Point { x: a, y: b } = p; // the `;`: expected a value of type u8 (a: u8)
```

instead of at `x`, `zz` or `a`, and would fail a rejection case written
to the rule. Fix: give each emitted assignment and its target its
binder's token position.

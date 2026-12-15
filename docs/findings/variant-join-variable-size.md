# A join with a variable-size variant: frozen `Enum..`, or not?

`docs/design/language/06.4-control-expressions.md` (§6.4) rule 4:
different-variant branches widen "to fixed-mode `Enum` when all variants
are fixed-size and no usage needs variable mode, else `Enum..` (§8.2)".
`docs/design/language/04.4-assignability.md` (§4.4): "variable-mode ADT
lvalues ... are frozen at construction and cannot be reassigned".

```honk
enum M { Ping, Name { s: u8[] } }
var x = if c { M.Name { s: f"a" } } else { M.Ping {} };
x = M.Ping {};

enum T { S { s: u8[] }, I { n: i64 }, E }
let z = match (match k { 0 => T.I { n: 5 }, _ => ts(k) }) {
    S & s => s.s.len, I i => i.n, E => -2 };   // ts returns T.S
```

honkc types both joins variable mode (`M..`, `T..`): it rejects
`x = M.Ping {}` ("a value of type M.. is frozen at construction") and
accepts the `S & s` binder. honki accepts the assignment and prints
`M.Ping`, and rejects the binder: "cannot bind the payload of
fixed-mode T by reference", so it treats these joins as fixed mode.

Question: is a join including a variable-size variant `Enum..` (frozen,
so `x = ...` is an error), or another shape that can be reassigned?

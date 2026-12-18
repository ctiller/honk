# Does a call's reference to a variable-mode ADT need `copy` at a fixed-mode destination?

`docs/design/language/04.1-values-and-passing.md` (§4.1): at a value-typed
destination a non-fixed "*lvalue* (a variable, field or element)" "is an
error unless it transfers a linear value", and such a destination "takes an
**rvalue** (a literal, a call's result, ...) or an explicit **`copy(x)`**".
The same paragraph is headed "**Non-fixed values are never copied
implicitly**".

A call's result that is a reference to non-fixed storage is an rvalue that
names storage:

```honk
enum Shape { Circle { r: i64 }, Square { s: i64 } }
fn pick(a: Shape..&) -> Shape..& { return a; }
fn area(v: Shape..&) -> i64 {
    let s: Shape = pick(v);
    return match s { Circle c => c.r, Square q => q.s };
}
```

By the list of rvalues the `let` is valid; by the heading it needs
`copy(pick(v))`. (In a branch of a control expression the section decides
it: "a reference alone does not provide ownership for a move".) At a
`Shape..` destination honki and honkc both reject the same initializer
without `copy`. At the `Shape` one both accept it, as
`tests/codegen/temporary_stack_base.honk` expects.

Question: is `let s: Shape = pick(v);` an implicit copy of a non-fixed
value, which needs `copy`?

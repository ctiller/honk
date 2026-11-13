# honki hides a qualifier before a later block declaration

`hiding_kind` and `decl_hides` in `honki/check/names.honk` put a block's
fn, struct, enum or type in scope throughout its block, but language §11.1
puts one after a `let`, `var` or `const` of its name in scope only from
its declaration on: `geo::area()`, then `let geo = 1;`, then `struct geo {
n: i64 }` reports "geo is a type" at the call, where main's honki printed
3 and 1 (likewise `var geo` then `type geo`). Fix: such a declaration
hides only from its own position on.

# honki copies on let m = &n of a relative-holding struct

`honki/check/relref.honk`'s `let_rel_copy` (line 230) rejects `let m = &n;`
for `n: Node { v: i64, me: Node&<u8> }` as "copying a value of type
Node", but language §3.8 makes an explicit `&lvalue` initializer infer a
reference (§4.1), and honk0 and honkc print 5. Fix: `&lvalue` is no copy.

# Plain initializers and reordered fields

Language §4.2's plain initializers name no field read or `as!`, yet
`tests/codegen/named_init_order.honk` reorders `c: p.b, a: p.a` and
`tests/coverage/tce_reorder_unchecked_cast.honk` reorders `a: x as! i32`
(open question F12).

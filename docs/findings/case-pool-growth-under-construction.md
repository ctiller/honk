# root_struct_global_growth lands inside `push`; pool growth is not judged

`tests/errors_tc/root_struct_global_growth.honk` expects "still under
construction" at 18:21 on `    Pools::first().push(extra<Pools>());`, where
`extra` pushes into `G::first()`, the pool whose element is being built.
`docs/design/language/01-core-concepts.md` §1.3(4) ("While a value is
under construction on stack S, nothing else may allocate on S") rejects
it. Column 21 is inside `push` (20–23); for `s.push(extra(s))` `honki`
reports this message at the growing call `extra` (here 18:25).

`honki check` exits 0 on the case and on these, each pushing into the
pool whose element is under construction:

* `extra()` (not generic) with `/ { Pools }` doing `Pools::first().push("a")`;
* `Pools::first().push(extra(Pools::first()))`, `extra` pushing its parameter;
* `Pools::first().push({ Pools::first().push("a"); "b" })`;
* `var s: u8[][>..] = []; s.push({ s.push("a"); "b" });`.

`honki/check/growth.honk` (`construction_growth`) records nothing when
the receiver's owner has no name (a pool member call), and
`honki/check/postuse.honk` (`judge_grow`) looks only at growth through a
callee's reference parameters and captured variables, not at a growth
written in the argument itself nor through a pool member.

Fix: move the case's column to the token the message names (`extra`,
18:25); in `honki`, give a pool member's array an identity as the storage
under construction (its pool code, `pool_at` in
`honki/check/instances.honk`) and match it against pushes and appends
through the same member, directly in the argument or in a callee.

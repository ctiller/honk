# Callee holder-store verdicts honki gives that no case pins

`store_from_args` (`honki/check/storeargs.honk`) now roots the holder a
call's argument names at the storage another reference argument names
where the callee's store summary stores that reference parameter itself
(`own_stored`, Prog.sown: `.=`, `&` of it, or a literal's reference or
optional field, written in the callee), not only where the argument is
an element or a whole array. Language §9.2 Return and Store
(`docs/design/language/09.2-roots-and-depth-check.md`) and §9.5 read-back
rule 2 settle each rejection; only
`tests/errors_tc/holder_copy_callee_store.honk` pins one. With
`struct B { v: f64 }`, `struct N { v: f64, link: B? }` and
`fn fill(xs: N[>..]&, b: B&) { xs.push(N { v: 1.0, link: b }); }`,
honki rejects, where main's honki accepts, a function holding
`var b = B { v: 2.0 }; var xs: N[>..] = [];` that calls `fill(xs, b)`
in a `for` loop and returns a copy of `xs[0]`, and one that calls it
once and returns `xs[0]` directly. Each needs a reject case under
`tests/errors_tc/`.

These stay accepted, as on main, and each needs an ok case: `fill`
doing `refs.push(b); xs.push(N { v: b.v, link: null });` (with `refs:
(B&)[>..]&`), or `let tmp = N { v: 0.0, link: b };` or `var r: B? =
null; r .= b;` beside `xs.push(N { v: b.v, link: null });`.

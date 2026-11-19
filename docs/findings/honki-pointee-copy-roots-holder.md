# honki roots a holder at a local whose pointee was only copied into it

`fn make() -> N { var k: i64 = 2; var xs: N[>..] = []; let r: i64& = k;
xs.push(N { v: r, link: null }); let x = xs[0]; return x; }` with
`struct N { v: i64, link: i64? }` copies `k`'s value into `v` (language
§4.1: a reference meeting a value is copied as its pointee) and holds no
reference (`link` is null; §9.2 Return: "Reference fields that were only
ever `null` return freely"). `honki check` rejects it at 2:120,
"returning a reference rooted in k, which dies with this function": `root`
of a struct literal (`honki/check/roots.honk`) takes each field value's
root, a value field's too, and the push roots `xs` there.

Fix: root a holder only at the values its reference or view fields and
elements take (as `ref_field` in `honki/check/leafroot.honk` tells); add
the program as an ok case.

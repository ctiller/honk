# honki rejects variable relative pointees

`honki/check/relref.honk:110` tests non-fixed, so it rejects
`struct G { me: G&<u16>?, xs: i64[] }` and `H&<u16>?` with
`H { n: i64, xs: i64[] }` as "cannot be resizable", though language §3.9
forbids only resizable pointees and §3.3 makes `T[]` variable. Fix: test
resizable only.

# honki drops a fixed-mode variant's pads

A variant's payload is a field list (`docs/design/language/14-grammar.md`
`variant`), and `pad n` inserts n bytes
(`docs/design/language/03.2-structs.md`). `honki/run/layout.honk`
(`cimage`, `lsize`, `cbyte`) pads only a variable-mode payload, and the
checker's sizes ignore variant pads, so with

```honk
enum F { A { x: u8, pad 3, y: u16 }, B }
// let fs: F[2] = [F.A { x: 7, y: 513 }, F.B];
```

`bytes_of(fs)` is 8 bytes in `honki run` (`0 7 1 2 1 0 0 0`); `honk0`
and `honkc` give 14 (`0 7 0 0 0 1 2`, then `B`'s tag at byte 7).

Fix: apply a variant's `pad n` and bare pads (`VInfo.pfirst`, `pn`) in
fixed mode as a struct's are, in the checker's sizes and in `cimage`,
`lsize`, `cbyte` and `vdecode`.

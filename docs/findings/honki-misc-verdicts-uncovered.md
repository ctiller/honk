# honki verdicts on single-value results and literals that no case pins

Each program needs an acceptance case under `tests/`.

Accepted:
1. `let x = from_bytes<u8[]>(img[..]); print(f"{x.len}");` and `let z:
   u8[] = from_bytes<u8[]>(img[..]);`: `x` and `z` are the array alone
   (main: "struct (u8[], bool) has no field len").
   `docs/design/language/07.1-declarations-and-generics.md` (§7.1): "In
   single-value contexts, only the first return value is retained".

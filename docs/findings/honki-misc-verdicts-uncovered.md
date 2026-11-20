# honki verdicts on single-value results and literals that no case pins

Each program needs an acceptance case under `tests/`.

Accepted:
1. `let x = from_bytes<u8[]>(img[..]); print(f"{x.len}");` and `let z:
   u8[] = from_bytes<u8[]>(img[..]);`: `x` and `z` are the array alone
   (main: "struct (u8[], bool) has no field len").
   `docs/design/language/07.1-declarations-and-generics.md` (§7.1): "In
   single-value contexts, only the first return value is retained".
2. `[[Txt { body: "a" }], [Txt { body: "bb" }, Txt { body: "ccc" }],
   [Txt { body: "dddd" }]]` (`Txt { body: u8[] }`), a `Txt[][3]`, and
   `ts != [Txt { body: "hey" }]` with `ts` a two-element such literal
   (main: "do not fill Txt[1]", "requires operands of the same type").
   §4.2 (`docs/design/language/04.2-construction-contexts.md`): a literal
   of variable elements is a `T[]`; §4.5 compares arrays by length.
3. `Two { a: 1.5, const for <C> in [1] { b: x, } }` (`x: u8`, `struct
   Two<A, B> { a: A, b: B }`) as `Two<f64, u8>` (main: "cannot infer
   generic parameter"). §6.5 (`docs/design/language/06.5-for.md`):
   fragments expand as struct initializer fields before semantic checks.
4. Rejected: `f(excl ww)` with `fn f(w: excl W&)` only reading
   `w.h.r.len`, `ww` holding `excl hh`, `hh` holding `excl a`, and `k =
   ww.h.r[..]` used after: "cannot call f: it shrinks a while k is still
   used". `docs/design/language/05.1-grow-only-arrays.md` (§5.1): the
   call is an excl use whatever its body does.

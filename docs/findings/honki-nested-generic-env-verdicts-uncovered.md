# honki verdicts on nested generic functions' enclosing types no case pins

Each needs an ok acceptance case under `tests/typing/`.
`docs/design/language/07.5-nested-functions.md` and
`docs/design/language/03.2-structs.md`: a nested function sees its
enclosing functions' type parameters and local types.
`honki/check/typeargs.honk` (`template_env`) now resolves a nested generic
function's signature with the bindings of every generic instance it is
nested in, as its body already was, at every nesting depth.

Main did not define these (`a block-local type naming an enclosing type
parameter, where no binding of it is in force`) or rejected them
(`unknown type: T`); honki now accepts them, with the output shown, for
`read(7)` and `read(true)`:
1. `fn read<T>(x: T) -> T { struct Box { v: T } fn get<U>(b: Box, u: U)
   -> T { b.v } get(Box { v: x }, 1) }`: 7 true; also calling `get` twice
   with `U` = i64 and bool.
2. The same with `get`'s body calling a nested `fn inner(c: Box) -> T`,
   or a nested generic `fn inner<W>(c: Box, w: W) -> T`: 7 true.
3. `fn read<T>(x: T) -> T { fn get<U>(y: T, u: U) -> T { y } get(x, 1) }`:
   7 true.

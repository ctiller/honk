# honki calls a block fn before its declaration after a let

With a global `fn pos() -> i64 { 1 }` and, in a block, `print(pos()); let
pos = 3; fn pos() -> i64 { 7 } print(pos());`, honki prints 7 and 7;
language §11.1 puts that block fn in scope only from its declaration, so
the output is 1 then 7, as honkc prints. Fix: call resolution uses
`decl_hides`.

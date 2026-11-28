# Does "zero-cost unwinding" constrain how an unwind is encoded?

`docs/design/language/07.9-return-from.md` ("Unwinding") says
`return ... from` and `unwind` exit by "zero-cost unwinding": "Intervening
functions propagate a hidden return discriminant."
`docs/design/language/13-c-representation.md` (the C representation) makes the
discriminant one thread-local integer, which every call that may unwind tests
after it returns.

"Zero-cost" usually means no cost on the path that does not unwind, while a
discriminant tested after each call costs a test and a branch on every such
call. honkc's planned control-flow lowering of effects
(honkc/le/EFFECTS.md §3.5) can encode an exit either as that flag or as a
return to an alternate address, which costs nothing on the normal path.

Question: is "zero-cost" a requirement on compiled code (no added work on
the non-unwinding path, which rules the flag out except on the C backend),
or a description that leaves the encoding to the implementation?

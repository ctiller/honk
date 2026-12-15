# `fuzz(gen, inv)`: whose row holds a generator's capabilities?

`docs/design/03.4-handler-scope.md`: "A capability used by a function value
(language §7.6), a block literal or a named function passed as an argument,
is handled where the value is passed: it joins the row of the function
containing the argument", except where the receiving parameter's constraint
names it. `docs/design/04.5-fuzzing.md` lets a generator's row hold, beside
`Fuzz`, "the capabilities its result's index types name" (effects §3.7), and
says `fuzz` discharges "install the handler" of `Fuzz`; any other capability
(save the always permitted `Check` and `Abort`, effects §3.1) is excluded by
the generator's row or, for a gen without `Fuzz`, by "No capability escapes"
in its demands (proofs §4.1). `fuzz` has no written signature. honki does
not check a `fuzz` with a function name as an argument: it says "does not
define this yet: a fuzz generator" (`honki/check/call.honk`), and honkc
accepts the call. The text does not settle:

1. **Index types.** Do the capabilities a generator's index types name join
   the row of the function whose `by` block holds the `fuzz`, as 03.4 says
   for a passed function, or is a ghost call (proofs §4.1, targets §5.2) an
   exception?
2. **`Fuzz`.** 03.4's exception needs a receiving parameter whose constraint
   names the capability, and `fuzz` declares none. Does `fuzz`'s handler
   keep a generator's `Fuzz` out of that row?

Question: what does the language say for 1 and 2?

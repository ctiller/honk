# May a compiler turn accumulator recursion into a loop?

bench/'s bintrees `check` is `1 + check(l) + check(r)`; Goose's emitter and
LLVM's TailCallElim turn the `check(r)` call into a loop (one recursive call
per node instead of two). honkc does not, and two rules may forbid it:

1. **Check::stack.** `docs/design/language/07.8-recursion.md` says every call
   that re-enters a cycle performs Check::stack, omitted only under a proven
   depth bound. The loop removes the `check(r)` call and its check, so on a
   deep right spine honki raises Check::stack where the loop never would.
   09.3's "the native stack could not hold another activation" does not say
   whether a call the compiler no longer makes still counts.
2. **Checked adds.** Turning `1 + a + b` into an accumulator reassociates
   checked `+` (09.3 overflow); with mixed signs a different add may trap, or
   none, and the reported failure differs.

Questions: may a compiler remove a cycle call (and its Check::stack) by turning
it into a loop; and may it reassociate checked adds where every operand is
proven non-negative (or in general)?

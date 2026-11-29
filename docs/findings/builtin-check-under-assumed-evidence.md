# Does a false built-in check under sorry/fuzz evidence perform its Check?

`docs/design/04-proofs-and-lean-kernel.md` says an assumed obligation (`sorry`,
`fuzz`, `--admit`) without a runtime check "is a proof hole: compiled code
owes nothing past it where false", and lists built-in `Check`s (index,
overflow, convert, ...) among obligations. `docs/design/05.2-demands-through-honki.md`
(around lines 46-49) lists only contracts as holes; honki performs the built-in Check
when such an obligation is false.

Question: for a built-in check discharged by `sorry` or `fuzz`, does a false
instance perform its Check (honki today) or is it a proof hole the compiler
may assume away?

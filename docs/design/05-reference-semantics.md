# 5. Reference semantics

Honk's semantics is stated twice: in prose, in this specification, and as
reviewed Honk code, the `honki` library (the Honk code under `honki/`,
`honki/driver/` aside). Neither prevails over the other. A disagreement
between them is a defect in the specification, resolved by its owner by
changing one or both.

## 5.1 The reference checker and `honki`

* The library holds the reference checker, the reference interpreter
  `honki`, the outcomes and obligations of its runs (§5.2), and the witness
  runner, which runs one call on literal arguments. It depends on no
  compiler; `honkc` uses it for proof checks. The `honki` binary
  (`honki/driver/`) runs programs, the acceptance suite, and witness calls
  with it, and carries no semantics.
* The **reference checker** gives the static semantics: it accepts a program
  or rejects it with a diagnostic (tools §7.2). It gives `honki` an accepted
  program with its names resolved and its types and instantiations (language
  §6.5, §7.7) known; its representation of a checked function is `Fn`.
* **`honki`** gives the dynamic semantics. It is a big-step, functional
  interpreter of the checked program that takes fuel, so every run ends. It
  interprets `with`, `resume`, `defer`, `unwind`, and `return … from`
  (effects §3, language §6.6, §7.9) directly, not through effect lowering
  (effects §3.2). A `proof` declaration called with literal arguments is a
  run, and a `spec fn` with a body is evaluated as a function is.
* A run ends in one **outcome**: normal completion with its value; a
  `return`, `break`, or `continue`; an unwind to its target; an `exit` with
  its status (language §9.3); an unhandled `Check` operation of a given kind
  or an `Abort` (effects §3.3); **requires violated**, a call's `requires`
  being false (§5.2); **hole**, another obligation being false that
  `runtime_check()` does not check (§5.2); **undecided**, spec code having
  reached a quantifier over an unbounded domain (§5.2); **stuck**; or **out
  of fuel**. The outcome carries the run's **output trace**: what it wrote
  to standard output, standard error, and files, in order.
* `honki` defines the **platform capabilities** (effects §3.5) itself, in
  place of the standard library's defaults that call native code: writes go
  to the output trace, and what a run reads (standard input, arguments,
  files, the clock) comes from its inputs and its tape. With no handler
  installed, both of `Clock`'s clocks start at 0, `Random::seed` is a tape
  draw, the environment `Env` reads is one of the run's inputs, and a call
  of `Process` is outside `honki`.
* **Threads** (language §11.2) run in `honki` as workers interleaved with
  the main program, sharing its globals and queues. A thread runs until it
  pauses: at `qget` while its queue is empty, at `thread_wait` while the
  worker it names runs, at `sleep_ms`, at a `qput` the queue's limit
  refuses, or at a `qpoll` finding its queue empty. `qget` and
  `thread_wait` stay paused until they can complete; the others leave the
  thread runnable, and their call completes as language §11.2 says when it
  continues. At each pause the tape picks the thread that continues: the
  next choice, reduced below the number of runnable threads, counts them
  with the main program first and then in the order they were spawned; an
  exhausted tape picks the first. A run in which no thread can continue is
  stuck.
* **Memory** is typed places (language §3.8) plus storage identities, so
  slot reuse, relocation, and stored and self-relative references (language
  §3.9, §9.4) are observable.
* `honki` tracks **borrow rights and claims** (language §9.5–§9.8) and
  **tracked values** (proofs §4.1) as it runs. A run that breaks a right,
  uses a moved value, moves one twice, or ends a value's scope without its
  move or discharge is stuck. That no program the reference checker accepts
  gets stuck is a theorem relating the two.
* A run is a function of the program, its inputs, one **tape** of choices
  (proofs §4.5), from which `Fuzz` draws are taken, and its **stack
  parameters**, those of the target being built (§5.3) and the budget
  global initializers run under (language §11.1). A call into a
  recursive cycle past the budget is `Check::stack`, as language §10.4 says.
  Floating-point operations follow IEEE 754. Executable integer arithmetic
  is at operand width (language §6.2); spec code's is on `int`, exact,
  neither wrapping nor performing a `Check`, and its `real` arithmetic is
  exact on rationals, each with `nan` besides (proofs §4.6).
* Each **target** declares its stack budgets, for a program and for a worker,
  its frame constant, of 0 to 64 bytes, its frame model, what an abstract
  frame counts (language §10.4), and its data-stack reservation, the
  `reservation_limit` of `check_length` (language §3.3). The host C target
  declares 8 MiB for a program, 8 MiB for a worker, a frame constant of 64
  bytes, language §10.4's model, and a reservation of 2 GiB. SPIR-V
  declares no budget: its backend requires a program without a recursive cycle
  (language §7.8), so `Check::stack` cannot arise there. A worker's budget
  binds a worker's calls in `honki` as in compiled code.
* **`honkic`**, a tool of its own, translates the library's Honk source,
  its state threaded by reference and each step spending fuel from a
  counter, into Lean state-passing functions (proofs §4.3). The library is
  written in what `honkic` accepts.

Design debt: how the tape reaches a program's own `extern fn` (language
§7.10), and how its specified behavior
reacts to it, is not yet designed; a run calling one is outside `honki`
until it is. Whether implementations
may choose among several permitted float results, as SPIR-V allows, with
`honki` choosing by the tape, is undecided. Interactions across threads
and programs may get a proof language of their own.

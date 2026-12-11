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
* `honki` defines handlers for the **platform capabilities** (effects §3.5 —
  `Stdio`, `Fs`, `Env`, `Process`, `Clock`, `Random`) in place of the standard
  library's native defaults: a run may supply fixed inputs (standard input,
  arguments, files, environment) or drive any of `Stdio` and the other system
  interfaces (`Fs`, `Env`, `Process`, `Clock`, `Random`) directly from the
  **tape** (§5.5), with writes recorded in the output trace.
* **Memory and extern access as effects.** **Memory** is typed places
  (language §3.8) plus storage identities, so slot reuse, relocation, and
  stored and self-relative references (language §3.9, §9.4) are observable.
  `honki` performs memory access through the `Memory` capability (in addition
  to `Foreign` for `extern fn` calls, effects §3.5, language §7.10).
  `honki::run` and compile-time global initializer evaluation in `honki::load`
  (language §11.1) install `honki`'s own deterministic `Store` handler; a
  caller of `honki::start`, `honki::run_main`, or `honki::call` may install its
  own `Memory` handler instead (including a tape-driven model or concrete
  runtime).
* **The host as an effect.** What a run asks of the platform where no
  handler of the program answers, `honki` asks through its `Host`
  capability. `honki::run` and `honki::load` install `honki`'s own handler,
  under which nothing outside the run is asked; a caller of
  `honki::run_under` may install one that answers from a concrete platform,
  and that run's writes go to the host, not to the output trace.
* `honki` tracks **borrow rights and claims** (language §9.5–§9.8) and
  **tracked values** (proofs §4.1) as it runs. A run that breaks a right,
  uses a moved value, moves one twice, or ends a value's scope without its
  move or discharge is stuck. That no program the reference checker accepts
  gets stuck is a theorem relating the two.
* A run is a function of the program, its inputs, one **tape** of choices
  (proofs §4.5, §5.5), and its **stack
  parameters**, those of the target being built (§5.3, or a case's
  `stack_reserve` frontmatter key, `docs/rules/testing.md`) and the budget
  global initializers run under (language §11.1). A call into a
  recursive cycle past the budget is `Check::stack`, as language §10.4 says.
  Floating-point operations follow IEEE 754. Executable integer arithmetic
  is at operand width (language §6.2); spec code's is on `int`, exact,
  and its `real` arithmetic is exact on rationals (proofs §4.6).
* Each **target** (§5.6) declares its stack budgets, for a program and for a worker,
  its frame size model (language §10.4), its data-stack reservation (the
  `reservation_limit` of `check_length`, language §3.3), and its permitted
  floating-point envelope (§5.6, language §12.2). `HostC`, `X86`, and `Aarch64`
  default to 8 MiB for a program, 8 MiB for a worker, and a data-stack
  reservation of 2 GiB (`HostC` `mul_add` fuses once on `aarch64` or `__FMA__`
  builds and rounds twice otherwise). GPU targets (`SpirV`, `Wgsl`) declare no
  stack budget: they forbid recursive cycles (language §7.8), so `Check::stack`
  cannot arise there. Whenever an operation's active target or `Math` handler
  has choice bits in §5.5, `honki` draws from the run's tape (§5.5). A worker's
  budget binds compiled code alone, threads being outside `honki` (below).
* **`honkic`**, a tool of its own, translates the library's Honk source,
  its state threaded by reference and each step spending fuel from a
  counter, into Lean state-passing functions (proofs §4.3). The library is
  written in what `honkic` accepts.

Design debt: how the tape reaches a program's own `extern fn` (language
§7.10), and how its specified behavior reacts to it, is not yet designed; a run
calling one is outside `honki` until it is. Threads (language §11.2) and
executing `lower(p)` byte emission (§5.3; the reference checker still enforces
`lower(p)`'s static and target-subset rules) are outside `honki`; interactions
across threads and programs may get a proof language of their own.

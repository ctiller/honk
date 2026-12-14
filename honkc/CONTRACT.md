# honkc: facts and the automation contract

Living document. It refines the design note in [ARCHITECTURE.md](ARCHITECTURE.md) §3
(facts, producers, one checker, consumers) and is changed with the code. It
governs honkc's internals; what a program means is the design docs'
(`docs/design/`). Open questions at the end are the owner's to decide.

## 1. The three roles

* **Proof layer.** Producers derive facts about the checked program (L1):
  bounds-check analysis, the prover, checked user proofs, contracts.
* **Base level (the contract).** The closed list of derivations an
  obligation with no `by`, or a user proof step, may rely on (§3). Legality
  consults only these; everything else a producer finds is `extra`.
* **One optimization layer.** Consumers look facts up and derive none of
  their own: check removal, the facts lowered to be/ir, be/opt, selection.

## 2. Facts

A fact is a proposition at a program point with a derivation: the rule that
made it and the fact it rests on (`Core::facts()`, `core/facts.honk`).
`--facts` prints the table; `facts_check` refuses a malformed fact or a mark
no fact made, and stops the build (`core/testdata/facts/run.py`).

| Proposition | Point | Means |
|---|---|---|
| `closed` | an L1 node with a built-in check | the check cannot fire |
| `unsigned` | a signed `/`, `%` or `>>` node | operands nonnegative, divisor positive |
| `range` | an assumed contract's node | there, an integer local lies in `[lo, hi]` |
| `nonnull` | an assumed contract's node | there, an optional-reference local is not null |

| Rule | Premise | Derives | Contract |
|---|---|---|---|
| `bce` | none recorded | either proposition, by `honkc/bce` | yes: the evidence rule counts a `closed` fact deriving from it |
| `prover` | none recorded | `closed` on a cast, `+`, `-`, by `honkc/proof` | no, unless a written `by` covers the node |
| `instance` | the fact at the generic body's node | the same proposition at an instantiation's node | as its premise |
| `inline` | the fact at the callee's node | the same proposition at the inlined copy | as its premise |
| `assume` | none recorded | `range` from each conjunct `x OP k`, `nonnull` from each `p != null`, of a `requires`, `invariant` or `assert` the front end assumes | no: it closes no check |

The level projects the table: a fact is used where its tier may drive
optimization (none at `-O0`, `proven` at `-O1`, any at `-O2`), else kept.
The marks backends read (`NF_NOBC`, `NF_NONNEG` of `Node.flags`) are the
used `closed` and `unsigned` facts. be/lower gives a used `range` or
`nonnull` to the variable's value at that point (`be/lower/assume.honk`), so
be/opt decides the comparisons and null-preserving selects it settles
(`be/opt/fold.honk`); the C emitter reads neither. The value carries it as a
same-type bitcast; be/opt drops those carriers last (`drop_carriers`), since
selection reads no fact and a carrier hid its operand from address folding
(bench `words`: 0.3% more instructions with them left in).

Why this matters: a check that runs teaches be/opt what it checked, through
its branch. An assumed contract emitted nothing, so proving an `assert`
made the code slower than checking it (bench `lru` with its four
`assert p != null` assumed: 17.4% more instructions than checked; 0.4% more
with the `nonnull` fact; 7.4% fewer once its carrier is dropped). Every proposition a check would have taught must reach
be/ir as a fact, or the ratchet costs speed.

Not yet as the design note has it:

* `bce` and `prover` facts record no premises, so a fact's tier is not its
  derivation's: it is the weakest obligation of the node's function, its
  callees and its callers (`stage_ir_opt.honk` `node_tiers`).
* Facts are withdrawn: the prover's at a generic body's node are taken back
  before the next instantiation is checked, once `instance` has carried them.

## 3. The contract (draft)

What an obligation with no `by` may rely on today is what `honkc/bce` closes.
This is that, as read from the code; a line marked P is pinned by a probe
(`core/testdata/contract/`, `// closed` and `// kept` lines). Nothing here
is promised until the owner moves it into the contract; the lettered
questions in §5 say what stands in the way.

**What is known** (a fact is `l - r <= c` over: 0, an integer variable, an
array's length; plus derived terms). Integers are machine ints other than
`u64` and varints; a condition with side effects is never used.

| | Source | Gives |
|---|---|---|
| S1 P | integer type narrower than 64 bits | its range |
| S2 | any length | `0 <= len <= cap` (at most 2^48) |
| S3 P | fixed array | its length is the constant |
| S4 | index or bound type (`I in a`, `I upto a`) | `0 <= v < a.len` (or `<=`) |
| S5 P | dominating comparison: `if`/`else`, early exit, `guard`, `&&`/`||` operands, `while` condition, `match` arm ranges | the comparison (`!=` only with one side known) |
| S6 P | `for` counter: range, count, array index | `lo <= i < hi` |
| S7 P | step counter: a variable stepped by 0 or 1 per iteration | `v <= i + c` |
| S8 P | pushes counted over a range or count loop (a count known `>= 0`) | the length after the loop |
| S9 P | `v = e`, `v++`, `v += k`, `v -= k` (provably not wrapping) | `v` equals, or shifts with its facts |
| S10 P | literals, slices, bindings; `push`, `pop`, `pop_n`, `clear`, `resize`, `append` | the new length exactly or its direction |
| S11 P | a check that has run: index, slice, index cast, `pop` | what it checked |
| S12 P | `x % m`, `x & m` (mask on the right only), `x / k`, `x >> k`, `x * k`, bounded sums | the result's bounds |
| S13 P | inferred over the function: a local kept `>= 0`, kept `<= len + c`, only increased | that, at every write |
| S14 P | assumed contract: `requires`, `invariant` (hoisted to the head for `while` only), `assert`; i64 names, `.len`, literals, `+`, `-` | the condition |
| S15 P | `ensures` after a direct call: `result`, parameters, `.len`, constants; `<`, `<=`, `==` conjunctions | the condition on the result |
| S16 P | whole program: every call site of an unexported function; a global, or an `excl i64&`, kept `>= 0` | the weakest bound all sites prove |
| S17 P | assumed `requires` or loop `invariant` naming `p.f`: p a parameter that is or refers to a struct, f an i64 field | the condition, where bce follows the field (an `excl` parameter's) |
| S18 P | `ensures` after a direct call naming `p.f`: p an `excl` parameter not `var`, the argument a parameter of the caller whose fields bce follows | the condition on the argument's field once the call returns |
| S19 P | a local reference rooted exactly at a pool's storage (`let d = Cap::pool();`) | its length, for a cast to the pool's index type (the pool only grows) |

**What is judged** (`closed` unless noted; J6 is the `unsigned` fact).

| | Check | Needs |
|---|---|---|
| J1 P | index | `0 <= i <= len - 1`; or an index of the pool's own type; or `a[a.index_of(r)]` |
| J2 | cast to an index or bound type | `0 <= x <= len - 1` (`<= len` for a bound) |
| J3 P | narrowing conversion | the value within the target's range |
| J4 P | signed `+ - *` | both operands bounded and every corner fits; or a constant step and the one bound it moves toward |
| J5 P | negation | `x > min` |
| J6 P | signed `/ % >>` done unsigned (closes the zero and `-1` checks) | dividend `>= 0`, divisor `>= 1` |
| J7-J11 P | `x += e`, `x -= e`, `x *= e`, `x++`, `x--` | as J4 on the variable |
| J12 P | `push`, `append`, literal `format` on a limited array | `len <= cap - n` |
| J13, J14 P | `pop`, `pop_n(n)` | `len >= 1`; `0 <= n <= len` |
| J15 P | slice | `0 <= lo <= hi <= len` |
| J16 P | a contract checked at run time (`requires`, `ensures`, `invariant`, `decreases` under `runtime_check()`) | its condition, a conjunction of comparisons of literals, variables, `p.f` and `x.len`; the check is then not made |

Never closed by bce: `resize`, `index_of`, `range_index`, `move_from`,
`check_length`, division by zero at an unsigned type.

**Limits** that make "closed" depend on more than the function's text:
no loop fixpoint (a loop's writes are forgotten, then S6, S7, S13 and S14
restore what they can); at most 200 facts, oldest dropped; a derived term
is forgotten at the next write anywhere; `--trust=unverified` inlines first,
so a callee is judged with its caller's facts; S16 reads every call site.

**The prover** (`honkc/proof`) judges contracts, not built-in checks: one
linear-arithmetic engine (Fourier-Motzkin with case splits, fuel 256) over
symbolic execution; hypotheses are the function's `requires`, parameter
ranges (not for i64 or u64), branch conditions, earlier asserts, executed
checks, `len >= 0`, loop invariants over one arbitrary iteration, and a
callee's `ensures` where it reads only literals and fields `p.f` of
reference parameters whose arguments are variables (S18's shape; not
`result`, though proofs §4.2 puts that in the floor; not on `sorry` or
`fuzz`), and an `invariant` of a `while` or `loop` discharged by
`runtime_check()`, which holds at the head because it is checked there. It
also closes some casts, `+`, `-`, negations and indexes (rule
`prover`), only in files with ghost code. It and bce share the assumed
contracts (S14, S17) and `ensures` (S15 bce only; S18 both).

**What a cursor needs.** A parser that keeps its position in a struct
behind an `excl` parameter (bench `calc`) had every `text[c.pos]` open:
nothing said `c.pos >= 0` after a call. S17 and S18 let the author say it
(`requires` and `ensures c.pos >= 0` on each function, an `invariant` in
each loop). What still stands in the way, each seen on `calc` or a probe:

* The prover forgets every field a reference could reach when a call is
  passed a value holding a reference (`pool.push(Expr.Bin { l: lhs, .. })`),
  so an invariant about `c.pos` fails at that loop's back edge. It has no
  reach by type, and does not use that `excl` parameters are disjoint
  (a write of `b.pos` forgets `a.pos`).
* A call discharged by `runtime_check()` is checked, but the prover does
  not then assume its `requires` (it does a checked `invariant`). Checking
  costs nothing where J16 closes the check; `calc` is left with one compare
  a loop iteration, where a loop's writes are forgotten at its head.
* bce keeps a local stepped in a loop `>= 0` (S13) but not a field; the
  loop needs the `invariant` written.
* A struct's type `invariant` is assumed by the prover and enforced
  nowhere (`docs/findings/type-invariant-unenforced.md`); bce does not
  read it.

## 4. Steps

1. Done: a fact table with derivations; `bce` and the prover as producers;
   marks as its projection; a checker for well-formedness; `--facts`.
2. Propositions beyond closed checks: the conditions `bce` assumes as
   facts, lowered to be/ir where a value carries them. Done for an assumed
   contract's bound of a local by a literal and its `p != null`. Not done:
   relations between two values (`i < xs.len`), which be/ir has no fact
   for; what a closed check itself said of its operands (the same loss, for
   a check bce or the prover closes); dominating comparisons (be/opt
   derives those itself, step 5).
3. `bce` split into rules, each one producer with its derivation recorded;
   rules move into the contract one at a time, each with probes.
4. One checker admits every fact; producers may then be wrong without harm.
5. be/opt and selection read facts only: their own range and guard analyses
   become producers or go. Today, besides bce and the prover: be/opt derives
   bounds from dominating branches and definitions (`guards.honk`,
   `bounds.honk`, `shape.honk`) and reads no Range fact there; x64 selection
   derives zero-extension and lane bounds from shape alone
   (`isel_fold.honk` `zero_upper`, `isel_vec.honk` `lane_max`) and reads no
   fact at all; the function facts WillReturn, NoUnwind and ParamReadOnly
   are made (`be/lower/facts.honk`) and read by nothing.

## 5. Open questions

a. Is the contract judged per rule (in or out) or per proposition shape
   (anything linear arithmetic proves from contract premises)?
b. S16 and the inlining limit make whether a program builds depend on other
   functions' call sites and on `--trust`. Contract, or `extra`?
c. The fact limit and the term cache make it depend on program size and
   statement order. Fix the limits in the contract, or remove them?
d. S13 is inferred, not stated by the author. Contract, or must the author
   write the invariant?
e. bce and the prover each know things the other does not (the prover has
   no `ensures` about `result`; bce has no general linear arithmetic). One
   engine, or two producers into this table? A `requires` bce could close
   is today an error if the prover cannot.
f. Does a `prover` closing with no written `by` ever count?
g. `extra` facts under `runtime_check()`: may they remove the check the
   author asked to keep, at any level?
h. Where does a fact's tier come from once derivations are exact? Today it
   is its function's weakest obligation, its callees' and (for a function
   with a `requires`) its callers', and the weakest of every obligation
   that is not local to a function. A fuzzed or `sorry` claim (`proof`)
   used to be one of those, though nothing can assume it (the prover
   applies a `proof` only once proved; `reject/claim_fuzzed_applied.honk`):
   honkc compiling itself made every fact `fuzz`, so `-O1` used none. It
   no longer counts (§6). Refinements, properties and globals still lower
   every function's tier; calls a `proof`'s own body makes still lower
   their callees' (2% of honkc's facts).

## 6. Measurements (x64, 2026-12-02 and -03)

* Every check treated as proven: 0 to 18% fewer instructions executed over
  the bench ports (`calc`, `graph_csr` 17 to 18%; `graph` 13%; `records_var`,
  `sexp` 9%; the rest 7% or less), and no faster on the clock overall.
  The ports' time is memory and dependency chains; a check is a predicted
  branch beside them (`sum` spends most of its time outside its loops).
* honkc built at `-O2` (every closed check gone) checked honkc 2 to 3%
  faster than built at `-O1` when `-O1` used none of its facts: 102.8 s
  against 105.6 s, the best of three runs each on an idle machine.
* honkc compiling itself at `-O1`: 21,761 of its 22,506 facts are used,
  where none were (question h); it checks honkc 3 to 5% faster (user time,
  three alternating pairs: 119.5 to 113.9 s, 107.6 to 104.4 s, 108.2 to
  104.3 s) and is 1.6% smaller.
* An `assert` assumed instead of checked (bench `lru`, §2): 17.4% more
  instructions with no fact lowered, 7.4% fewer with it.
* bench `calc` with `c.pos >= 0` stated (four functions' `requires` and
  `ensures`, two loop invariants, two calls checked where the prover
  cannot follow): its 13 parser index checks close, and with J16 ten of its
  17 contract checks; 8.8% fewer instructions (4.1% before J16). The
  port's ceiling is 17 to 18%.
* One `ensures 0 <= result && result < k` on the bench ports' `xs_mod`
  (`bench/honk/rng.honk`; its check closed by J16, so free at `-O1`): `graph`, `graph_csr` 5% fewer
  instructions; `respond`, `sum` 3.2%; `records_fixed` 2.9%; `respond_stream`,
  `records_var`, `lru` about 2%; `calc` 0.3% more. A build does not inline
  before bce (`check` does, under `--trust=unverified`), so without it bce
  knows nothing of a helper's result, and `check --checks` lists checks
  closed that a build keeps (question b).
* That `ensures` first made `lru` 3.2% slower: closing `a * a` put a NonNeg
  fact on `(a * a) / KEYS`, and be/opt took the fact in place of the range
  the operands give (`shape.honk`, and `fold.honk` likewise for a Range
  fact), so a later `key as i32` stayed. Each takes the narrower now.
* honkc built by its own x64 backend (`-O2 --trust=unverified`) was the
  slower compiler: checking honkc took it about 175 s against 109 s
  built through C, and `build --backend x64 honkc/main.honk` 789 s
  against 586 s (2026-12-02). Profiled since, none of it was checks:
  a quadratic scan in x64's ipra (both builds); every slot cleared in
  every prologue (a 30 KB frame a call in tc); a data stack's top
  published before each load; packed records copied a word at a time,
  so that a field read after the copy straddled two stores; match arms
  of many variants as a compare each; fields read ahead of the test that
  wants them. With those gone (2026-12-03) the same build takes the
  x64-built compiler 282 to 283 s and the C-built one 362 to 372 s
  (three pairs, at 363000f3). Of that margin most is one thing that is
  no backend improvement: with `--trust=verified` hard the build is
  mostly be/ra's checker sweeping every location, and its sweeps now run
  over views, which x64 vectorizes and gcc (as cg emits them) does not.
  Before `--trust=verified` was hard, with be/opt in the build, the two
  were within noise of each other (313 to 321 s against 319 to 329 s).
  What x64 still lacks, and the checker's change works around: it knows
  nothing of which stores can reach an array's header, so a loop that
  stores through an array reads the header again on each trip.
* The C emitter emits nothing for an assumed contract. bench `lru` with
  its asserts assumed runs as many instructions through C as checked
  (through x64, 7.3% fewer), and giving gcc each assumed condition as
  `if (!c) __builtin_unreachable()` changed nothing there.

So a closed check's own instructions are the small part. What a proof is
worth to the backend is what it lets be/opt conclude, and a proof that
reaches be/opt as nothing is worth less than the check it replaced.

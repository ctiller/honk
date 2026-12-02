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

| Rule | Premise | Derives | Contract |
|---|---|---|---|
| `bce` | none recorded | either proposition, by `honkc/bce` | yes: the evidence rule counts a `closed` fact deriving from it |
| `prover` | none recorded | `closed` on a cast, `+`, `-`, by `honkc/proof` | no, unless a written `by` covers the node |
| `instance` | the fact at the generic body's node | the same proposition at an instantiation's node | as its premise |
| `inline` | the fact at the callee's node | the same proposition at the inlined copy | as its premise |

The marks backends read (`Node.nobc`, `Node.nonneg`) are a projection of the
table: the facts whose tier the optimization level lets drive optimization
(none at `-O0`, `proven` at `-O1`, any at `-O2`).

Not yet as the design note has it:

* `bce` and `prover` facts record no premises, so a fact's tier is not its
  derivation's: it is the weakest obligation of the node's function, its
  callees and its callers (`stage_ir_opt.honk` `node_tiers`).
* Facts are withdrawn: the prover's at a generic body's node are taken back
  before the next instantiation is checked, once `instance` has carried them.

## 3. The contract (draft)

What is relied on today is "whatever `honkc/bce` closes"; it is not yet a
list of rules. Draft v1 from ARCHITECTURE §3, each to become a named rule
with probes before it counts as contract:

1. facts from dominating comparisons;
2. loop-counter bounds of `for`, and of `while` with a monotone counter;
3. `len >= 0`;
4. constant folding;
5. `requires` at entry, `ensures` after calls;
6. checked user proofs (`assert`, `invariant`, lemmas) as premises.

The language's floor (proofs §4.2) is the specification's; this list is what
honkc guarantees, and it only grows.

## 4. Steps

1. Done: a fact table with derivations; `bce` and the prover as producers;
   marks as its projection; a checker for well-formedness; `--facts`.
2. Propositions beyond closed checks: the conditions `bce` assumes
   (`requires`, `invariant`, `assert`, dominating comparisons) as facts, and
   lowered to be/ir where a value carries them.
3. `bce` split into rules, each one producer with its derivation recorded;
   rules move into the contract one at a time, each with probes.
4. One checker admits every fact; producers may then be wrong without harm.
5. be/opt and selection read facts only: their own range and guard analyses
   become producers or go.

## 5. Open questions

* Is the contract judged per rule (a rule is in or out) or per proposition
  shape (anything linear arithmetic proves from contract premises)?
* Does a `prover` closing with no written `by` ever count, or only `bce`'s?
* `extra` facts under `runtime_check()`: may they remove the check the
  author asked to keep, at any level?
* Where does a fact's tier come from once derivations are exact: today it
  is the weakest obligation of the node's function and its callers.

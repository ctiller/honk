# 4. Proofs and the Lean Kernel

## 4.1 Surface proof language

Proof and demand code uses Honk syntax and types; it is ghost (erased before emission):

* **`spec fn`**: pure mathematical functions for specs; may be bodiless
  (`spec fn valid(d: const Doc&) -> bool;`) in a demand and defined elsewhere
  in the namespace. `reveal f;` and `hide f;` control whether automation unfolds
  `f`'s body.
* **`proof` declarations**: static theorems and demands
  (`proof [name]<T>(params) [requires P;] body [decreases D;] [by { ... }];`),
  checked for termination and exported into ambient facts:
  * Parameters may carry refinements (`n: i64 where n >= 0`); multi-parameter
    hypotheses use `requires`.
  * `body` is a boolean expression or `{ stmt*; bool_expr }` block.
  * Executable `fn`s may be called in `proof` bodies and contracts with their
    `honki` semantics (targets §5.1) (`proof(x: Doc) parse(write(x)) ==
    canonicalize(x);`). No capability escapes (`/ {}`): capabilities are
    handled with `with`, and calls owe obligations to terminate without an
    unhandled `Check` (`with Check { ... }` may catch one).
* **Contracts and obligations**:
  * `requires P` and `ensures Q` on functions and capability members (`result`
    names the return value in `ensures`), `invariant P` on loops (language
    §6.4), and `decreases D` on loops and recursion (language §6.4, §7.8).
  * A `Check` (`index`, `range`, `capacity`, `overflow`, `divide`, `convert`,
    language §9.3), call `requires`, function `ensures` (at each return),
    `assert`, loop `invariant`, `decreases` (language §6.4, §7.8), refinement
    binding/assignment/cast, and `tracked` discharge are obligations taking
    evidence from `unimplemented < unverified < sorry <
    checked < checked_fuzz < fuzz < proven` (§4.4). One with no written `by`
    that automation (§4.2, language §10.5) proves is `proven` (elidable at
    `-O1+`); else it needs `by { ... }` (`proven`), `by { fuzz(); }` (`fuzz`),
    `by { runtime_check(); fuzz(); }` (`checked_fuzz`), `by { runtime_check(); }`
    (`checked`), or `by { sorry("..."); }` (`sorry`), except under `--admit`
    (stages §6.1, §6.2). Elision follows `-O0`/`-O1`/`-O2` (targets §5.3).
    An assumed obligation (`sorry`, `fuzz`, or `--admit`) without a runtime check
    is a proof hole: compiled code owes nothing past it where false (targets §5.3).
  * `requires` takes evidence at each call (`f(x) by { ... }`), a function's
    `ensures` in its trailing `by` block, and a member's `ensures` at each
    `resume` (effects §3.1); a `by` on `requires` or `ensures` is a compile
    error (language §14.1). A call in a `proof` declaration's body takes the
    declaration's evidence only when no applicable expression or block evidence
    exists, subject to §4.8's body boundaries.
* **Partial types, `spec` fields, and type `invariant`s**:
  * `struct`s may declare ghost `spec` fields (`spec model: T`), type
    `invariant P;` (fields in scope), and trailing `..` (`struct Name { ..., .. }`,
    or `struct Name;` for `{ .. }`) completed by the concrete `struct`; `enum`s
    may carry `invariant P;` (`self` in scope, via `match self`) and per-variant
    `invariant P;` (payload fields in scope).
  * Type `invariant`s hold at construction and field/whole-value mutation
    (targets §5.2). Multi-assignment (`x.a, x.b = ...;`) and block proofs
    (`{ ... } by { ... }`) defer checks and ghost updates until their end.
* **Quantifiers**: `forall x: T, y: U, P` and `exists x: T, P` are boolean spec
  expressions (in `spec fn`s, contracts, and proofs) whose body `P` extends as
  far as it can. A `by` block proves `exists` with `use e;`, leaving `P` with
  `e` for the bound name; outside `by` blocks `use` is an identifier (language
  §14.1).
* **Proof statements and blocks**:
  * `assert P;`, `assert P by { ... };`, and
    `calc { a == b by { ... }; <= c by { ... }; }`. `assert` is only a
    statement (language §14.1); a run-time assertion is
    `assert P by { runtime_check(); };`. `assert o` for an optional `o` means
    `assert o != null` (language §3.8). Flow typing narrows after `assert` as
    after `if P` (language §3.8), whatever its evidence, adding no check.
  * `fuzz()` and `fuzz(gen)` / `fuzz(gen, inv)` in `by { ... }` discharge an
    obligation by property testing; `sorry("prose reason")` assumes one, with a
    warning (tools §7.2).
  * `runtime_check()` in `by { ... }` discharges a decidable obligation at
    `checked` (or `checked_fuzz` with `fuzz(...)`, in either order) by
    evaluating it at run time where it arises, a false one performing its
    `Check` (`Check::contract` for contracts/asserts/refinements, language
    §9.3). One on a `proof` declaration, a quantified obligation (`forall` or
    `exists`, bounded or not), or a `calc` step is a compile error. Calling the
    built-in `runtime_check`, `fuzz`, or `sorry` outside a `by` block is a
    compile error.
* **Expression and out-of-line function proofs (`by { ... }`)**:
  * `e by { ... }` evaluates `e` once at run time, keeping its type, value, and
    lifetime, and discharges `e`'s obligations with `{ ... }`.
  * `fn name(params) -> Ret by { ... }` (or trailing `by`) supplies evidence
    only for declared or inherited `ensures` of the matching body or demand
    in its namespace (`result`, parameters in scope). A body inherits demand
    evidence. Body obligations, even return refinements, cannot use it or
    its proof facts: use expression or block evidence. `return by { ... }`
    attaches evidence to a bare return.
* **Refinement types (`T where P(it)`)**:
  subtype of `T` with predicate `P(it)`, including index refinements
  `i64 in a` (`0 <= it && it < a.len`) and `i64 upto a` (`0 <= it && it <= a.len`).
* **Spec types**: `int`, `nat`, and `real` (§4.6).
* **Linear `tracked` types**:
  `tracked struct` and `tracked enum` declare move-only values (exec or ghost).
  One may end its scope unmoved only where its type's (or active variant's)
  `discharge requires P(it);` holds (proved, or assumed under `--admit`); else
  it must be moved. Storage ownership and tracked values obey the same
  resource-flow rules (language §9.8) across parameters, results, aggregates,
  and control flow; admission never permits duplication or use after move.
* **Whole-function and evidence properties (`verified(p, q)`)**:
  predicates `property spec fn name(f: Fn) -> bool` over a function's checked
  form `Fn` (targets §5.1), plus built-in properties:
  * `proven`: every obligation has tier `proven` (forbidding `fuzz`,
    `checked_fuzz`, `runtime_check()`, and `sorry`), written on a declaration or
    at file top (`verified(proven);`).
  * `abortfree`: no run in `honki` ends in an unhandled `Check` or `Abort`
    (targets §5.2): every obligation in the function and callees (all 6 `Check`
    kinds above plus contracts; block literals judged on their body; builtins
    except `abort`, and `extern fn`s, are `abortfree`) has tier `>= fuzz`,
    `Check::stack` is eliminated by §7.8's `proven` depth bound (or handled),
    and no unhandled `Abort` (`abort()` included) escapes.
  * `total`: empty row, `abortfree`, and termination (targets §5.2).

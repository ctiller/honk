# Proof obligations through Lean and honki

`honkc obligations <file> -o <out>.lean` writes each obligation's
verification conditions (VCs) as Lean 4
([`proof_export.honk`](../proof_export.honk), [`proof_lean.honk`](../proof_lean.honk)).
[`xcheck.py`](xcheck.py) checks them with the `lean` binary and against
`honki`, which supplies the semantics
([05.2](../../../docs/design/05.2-demands-through-honki.md)).

## The export

An obligation has one VC per instance the prover proved: a loop head on
entry, at the end of the body (`back`) or a `continue`; a measure at
entry or at a call into its cycle; otherwise where the obligation arises
(`-`). A path the prover shows cannot be taken is a `dead` VC, `hyps → False`.
For each VC the file has:

* `ob<o>_<v>_P`: the obligation's expression, translated from the source
  over its **leaves** `l0, l1, …`. A leaf is a scalar the expression reads:
  a local, parameter, `result`, `old(p)`, or a path through fields and
  elements (`x.f`, `xs[0]`, `xs[i]`, `x.len`, `x.cap`). For a measure, P is
  `0 ≤ D` at entry and `0 ≤ D ∧ D < l_prev` at a return to the head or a call.
* `ob<o>_<v>_ctx`: the prover's hypotheses and each bound leaf equal to
  its symbolic value, over the prover's atoms.
* `theorem ob<o>_<v>`: under the hypotheses, P of the leaves' values.

P is translated from the source independently of the prover's goal, so a
proof of another statement does not check. Machine arithmetic follows
the prover: signed operations are exact, since overflow is its own
obligation, and unsigned ones wrap. `/` and `%` truncate; the file's
header lemmas give their facts. Comment lines `-- @ob`, `-- @vc` and
`-- @gap` describe each obligation, VC and untranslated case. A failed
instance exports P only (`unheld`). A VC whose expression P cannot translate
is `raw`: its theorem states the prover's own goal and is checked by Lean,
but it is tied to no source and honki checks nothing about it.

Each held VC's theorem is proved from a certificate of honkc's own
`omega` search (below), not by Lean's `omega`, where the export can tie
P to the prover's goal; elsewhere by `omega`, with a gap saying why.

## The checks

[`xcheck.py`](xcheck.py) takes each `_ok` case in [`cases.txt`](cases.txt)
and its proof-phase `_reject` twins, exported under `--admit`. It runs
honki with `--obs-out` (honki/run/obtrace.honk) on `main`, on the twin's
`witness`, and on sampled calls of each function with scalar parameters.
Each recording of an obligation gives its instance, whether it held, and
its leaves' values. One Lean file per export then holds:

1. **the export**: every theorem must check;
2. **agreement**: for each recording, `P` (or `¬ P`) on the recorded
   values must hold by `decide`, as honki recorded it. Copies of a
   `const for` statement share a position, so a recording agrees when every
   P of one of those obligations does;
3. **coverage**: for each recording of a proven obligation, some VC at that
   position and instance has a context Lean cannot refute on those values.
   A state honki reached that no VC covers fails. So does a recording of a
   proven obligation that honki found false, and a recorded instance where
   the export has VCs but none at that instance.

Coverage relies on `omega` failing to refute the context. An `omega`
incompleteness passes as consistent, so this check fails open.

Mutations it catches: exporting `<` as `≤` (Lean still accepts every
theorem of `loop_invariant_range_ok`; the twin's witness disagrees), and a
leaf bound one off (Lean rejects the theorem, and coverage fails).

## honkc's own proofs

Each held VC also gets `theorem ob<o>_<v>_cert`: under the VC's
hypotheses, the prover's goal, proved by a certificate of honkc's own
`omega_prove` search ([`proof_omega_cert.honk`](../proof_omega_cert.honk),
[`proof_cert_lean.honk`](../proof_cert_lean.honk)) rather than by Lean's
`omega`. The certificate records the search's case splits and goal steps,
and at each leaf the Fourier-Motzkin rows its contradiction uses: which
hypothesis row each input is, and each derived row's two parents and
multipliers, with honkc's gcd tightening. [`HonkCert.lean`](HonkCert.lean)
is the checker and its soundness proof (Lean core only). honkc writes its
text into the header of each file that has a `_cert` theorem
([`certheader.py`](certheader.py) regenerates
`honkc/proof/proof_cert_header.honk` from it; `--check` is run by
`gate.sh`), so each file still checks with a bare `lean`. A `_cert` proof is
`HonkCert.sound` applied to the closed certificate, checked by
`decide +kernel`; the hypotheses and goal are definitionally the AST's
meaning, so no tactic searches. [`certtest/`](certtest/README.md) holds
hand-written cases and wrong certificates Lean must reject.

The VC's own theorem `ob<o>_<v>` (its statement unchanged: P of the
leaves' values) is proved by `HonkCert.tied` from the same certificate and
P **reflected**: lean_expr ([`proof_export.honk`](../proof_export.honk))
writes P a second time as a `HonkCert.PF` over leaf slots (`.leaf i`,
`.bleaf i`, literals, `+ - *`, negation, `Int.tdiv`, `Int.tmod`, an
unsigned wrap's `%`, `∧ ∨ ¬`, the six relations), whose `eval` is P's text
by definition, each leaf a `Lin` over the certificate's atoms (its value)
and each bool leaf `decide` of its proposition. The kernel evaluates
`checkRoot … && tie …`: `tie` substitutes the leaves' values, normalizes
each side of a relation to a row over the atoms (a quotient or remainder by
a constant to the certificate's atom for it, constants to their values),
and checks that P has the goal's connectives and each relation is the
goal's up to its rows (`a < b` as `a + 1 - b ≤ 0`, an equality either way
round); a bool leaf must be the goal's proposition constructor for
constructor. `HonkCert.tie_ok` proves P ↔ the goal then, so `tied` gives P.
A raw VC's theorem states the prover's goal itself and is proved by
`HonkCert.sound`, as its `_cert` theorem. honkc runs the same check
([`proof_cert_tie.honk`](../proof_cert_tie.honk)) and writes the omega
proof and a `source tie:` gap where it declines (an `if` or a comparison of
bools in P, a wrap of a term that is not constant, a leaf the export does
not bind, a goal that is not P relation for relation). `xcheck.py` fails a
theorem proved by omega without a `source tie:` or `certificate:` gap.

## Kernel checkers

[`kcheck.py`](kcheck.py) checks honkc's exports with every Lean kernel
checker in a list ([`checkers.txt`](checkers.txt) by default, `--checkers`
for another). The exports are combined into one Lean module, each in a
namespace of its own, so the core library they share is checked once;
Lean elaborates it and lean4export (github.com/leanprover/lean4export,
not in the repository; `LEAN4EXPORT` names its built source directory)
writes the module and everything it uses as one export file. A checker is
`name: command`, `$IN` the export file, with the Lean Kernel Arena's exit
statuses: 0 accept, 1 reject, 2 decline. The exports pass only when every
listed checker accepts them. The list holds Lean's own kernel
(`leanchecker --from-export`, Lean v4.35.0 or later; `LEANCHECKER` names
it) and honkc's native kernel ([`honkc/kernel/`](../../kernel/README.md));
lean4lean, nanoda or any other Arena checker can be added by a line.

```bash
build/cap.sh 24G timeout 10800 python3 honkc/proof/lean/kcheck.py
```

## Commands

```bash
build/cap.sh 10G timeout 3600 honkc/proof/lean/gate.sh
```

`gate.sh` uses `build/honkc` and `build/honki`, or `$HONKC` and `$HONKI`.
It exits nonzero on a failed check, a gap not in [`gaps.txt`](gaps.txt), or
a listed gap no longer seen. To check named cases:
`python3 honkc/proof/lean/xcheck.py tests/proofs/<case>.honk`.
`--write-gaps` rewrites `gaps.txt` with the gaps seen. Outputs go to
`build/xcheck/`.

## Gaps

Each line of `gaps.txt` is an obligation outside the exported fragment,
compiler work rather than a contract defect:

* P untranslated: `u64` values (the prover models them as bit patterns),
  spec `int`/`nat` and spec conversions (proofs §4.6), calls, quantifiers,
  optionals, bitwise operators, casts;
* proof sites without instance VCs yet: refinements, `proof` claims
  (`demand`), tracked discharges, `calc` steps, a lemma's instantiated
  obligations;
* a quotient by a variable, whose facts the prover takes from its kind;
* honki recordings at positions honkc reports differently, such as a call's
  `requires` under `by` (honki: the call; honkc: the `by`).

* a held VC without a `_cert` theorem (above): `certificate: <reason>`,
  where the certificate would use a fact the export does not state (a
  quotient by a variable) or a step HonkCert does not take;
* a held VC whose theorem is proved by omega: `source tie: <reason>`, where
  P and the prover's goal legitimately differ (an unsigned wrap the prover
  states unwrapped in range or as a remainder; an `if`; a comparison of
  bools) or honkc's mirror of `HonkCert.tie` declines.

Not yet built: a check of the export by a self-hosted kernel checker.

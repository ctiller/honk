# HonkCert certificate examples

[`../HonkCert.lean`](../HonkCert.lean) is a checker for certificates of
honkc's `omega` prover ([proof_omega.honk](../../proof_omega.honk)), with
its soundness theorem `HonkCert.sound` proved once. A VC's certificate
theorem states the VC exactly as the export writes its raw form and is proved by

```lean
theorem ob<o>_<v>_cert <the raw theorem's binders> :
    <lean_prop goal> :=
  HonkCert.sound [env] [atoms] [hs] [facts] g cert
    (by decide +kernel) ⟨rfl, …, trivial⟩ ⟨_lenK, …, trivial⟩ ⟨_h0, …, trivial⟩
```

The kernel evaluates `checkRoot atoms hs facts g cert` on closed data; the
hypotheses and the goal meet `F.eval env …` by definitional unfolding. An
empty conjunction is `trivial`, not `⟨trivial⟩`.

## Files

* `cases/`: certificate theorems for real VCs. Ten are raw VCs from
  `build/xcheck/*.ok.lean` (lean-export worktree), binders and goal copied
  verbatim. Three come from [`src/`](src): `dead_ok.honk` (a dead VC,
  hyps → False) and `mod_ok.honk` (`%` and `/`), exported with
  `honkc obligations` (lean-export `build/honkc.new`); their goals are the
  prover's goals as `build/honkc`'s older export prints them. They cover
  conjunction, disjunction and disequality splits, a length fact, `Int.tdiv`
  and `Int.tmod` atoms with their division facts, gcd tightening, conjunction,
  disjunction and disequality goals, i64-range literals and a dead VC.
* `reject/`: for each case, wrong certificates (a multiplier one too large,
  a wrong row index, a wrong split index) shown rejected:
  `checkRoot … = false := by decide +kernel`.
* `fail/`: certificate theorems with wrong certificates; each must fail to
  check, with `decide` reporting the proposition false.

The certificates were found by a throwaway Python mirror of the checker with
a simplified search; honkc's own emitter replays `omega_prove` instead.

## Commands

```bash
honkc/proof/lean/certtest/run.sh
```

It writes to `build/certtest/` (`OUT=`), caps every run with
`build/cap.sh 6G timeout 600` (`CAP=`), and exits nonzero on any
failure. Each file in `cases/` and `reject/` is checked two ways:

* **inline**, as honkc writes an export: the export's `set_option` lines,
  the text of `HonkCert.lean`, then the case, checked by a bare `lean`:

  ```bash
  CAP=build/cap.sh
  mkdir -p build/certtest
  { printf 'set_option linter.unusedVariables false\nset_option linter.unusedSimpArgs false\nset_option maxRecDepth 8192\n\n'
    cat honkc/proof/lean/HonkCert.lean; cat honkc/proof/lean/certtest/cases/ebc_ob1_1.lean; } > build/certtest/x.lean
  $CAP 6G timeout 600 /srv/ci/elan/bin/lean build/certtest/x.lean < /dev/null
  ```

* **imported**, a development convenience: build the olean once, then
  `import HonkCert`:

  ```bash
  mkdir -p build/certtest/olean
  (cd honkc/proof/lean && $CAP 6G timeout 600 \
     /srv/ci/elan/bin/lean -o ../../../build/certtest/olean/HonkCert.olean HonkCert.lean < /dev/null)
  { echo 'import HonkCert'; cat honkc/proof/lean/certtest/cases/ebc_ob1_1.lean; } > build/certtest/y.lean
  $CAP 6G timeout 600 env \
    LEAN_PATH=$PWD/build/certtest/olean:$(/srv/ci/elan/bin/lean --print-libdir) \
    /srv/ci/elan/bin/lean build/certtest/y.lean < /dev/null
  ```

`lean -o` must run from the directory holding `HonkCert.lean` (the module
root). The script also checks that `HonkCert.sound` and every theorem in
`cases/` depend only on `propext`, `Classical.choice` and `Quot.sound`.

## Timings (2026-11-27, Lean 4.33.1, 32-core host)

| file | wall | user CPU |
|---|---|---|
| empty file (`lean` startup) | 0.15 s | 0.09 s |
| `HonkCert.lean` inline, nothing else | 0.79 s | 1.9 s (1.45 s with `-j1`) |
| one case, inline | 0.75–0.82 s | 1.8–2.0 s |
| one case, imported | 0.17–0.25 s | 0.11–0.17 s |
| all 13 cert theorems in one file, imported, `-j1` | 0.85 s | 0.77 s |

So the pasted checker costs about 0.65 s wall (1.3–1.8 s CPU) per exported
file, and each certificate theorem about 50 ms of CPU, mostly elaborating
the AST literals and the definitional match against the text (kernel
evaluation of `checkRoot` is a small part). `by decide` costs about the same
as `by decide +kernel`; `rfl` times out on `ebc_ob6_6` (it evaluates in the
elaborator), so it must not be used.

C evaluation-order regressions

Install this directory as honkc/cg/testdata/evaluation_order. Run an already
built compiler (no build is performed):

  python3 honkc/cg/testdata/evaluation_order/run.py --honkc /path/to/honkc \
    --out /tmp/c-order-results

The enclosing repository supplies stdlib by default; external copies require
--repo-root /path/to/repo. Default backends are c, ir, x64, a64; --backends
selects a subset. --out must be a new directory. Timeout defaults to 90 seconds
per case/backend; --timeout overrides it. The runner exits nonzero on failure.

Twelve probes independently check left-to-right evaluation and short-circuit
suppression. Competing overflow, index, division, conversion and slice traps
make reordering observable; reversed pairs distinguish enforcing order from
merely prioritizing a trap category. Call arguments and indexed compound
assignment exercise their own sequencing sites. The suppression case must
print exactly false followed by newline and must not evaluate its right side.

Trap cases require status 70, empty stdout and the expected category of the
FIRST anchored "honk runtime error:" message. Filenames, source excerpts,
compiler diagnostics and later runtime messages cannot satisfy that match.
Frontend failures are failures. Successful cases require exact stdout and no
runtime trap. Timeout byte output is decoded with replacement before JSON.
All results record command, source/compiler hashes, stdout, stderr and status.
Package files are hash-checked; empty or incomplete fixture sets are rejected.

Original external evidence (before canonical formatting of two call fixtures):
- c-order-expanded-baseline: 48 outcomes, 43 pass, five C failures only.
- c-order-v3-results: 48 outcomes, all pass across the four backends.
The five baseline failures are overflow_before_index, index_before_divide,
cast_before_index, index_before_cast and overflow_before_slice. evidence.json
records result-file/compiler hashes and failed expectations. Oracles follow
language evaluation order, not candidate output. These are compiler-internal
regressions; no specification or acceptance tests were modified.

Integrated probes preserve the original tokens; two call fixtures only change
canonical whitespace. Integrated runner results record the formatted hashes.

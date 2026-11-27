# Semantic metadata reuse regressions

Run with an already-built compiler, from the repository root:

```sh
python3 honkc/opt/testdata/metadata_reuse/run.py --honkc build/honkc
```

The default runs all 12 source fixtures with IR, x64, and A64, with metadata reuse enabled and disabled, then six adversarial-validator runs through the actual typed-Core pipeline. Runs are serial; the script does not build a compiler. The repository root defaults to the installed script location. For an external copy, pass `--repo-root /path/to/checkout`. Optional `--out results.json` records executable/source hashes, exact commands, outputs, actual trap kinds, and group counts.

Useful smaller runs:

```sh
python3 honkc/opt/testdata/metadata_reuse/run.py --honkc build/honkc --suite sources --backends ir --mode both
python3 honkc/opt/testdata/metadata_reuse/run.py --honkc build/honkc --suite validator
python3 honkc/opt/testdata/metadata_reuse/run.py --honkc build/honkc --case prefix_widths --backends ir
```

`--backends c ir x64 a64` includes the optional C reference backend. C has no semantic metadata consumer and runs once, with no plan-count requirement. There is a known baseline C discrepancy in `overflow_before_index`: C reports the later bounds failure rather than the earlier checked overflow. The runner reports this as `KNOWN-BASELINE-FAIL`, counts it as a failure, and exits nonzero. It does not change the semantic overflow oracle to match a backend. The native defaults avoid this unrelated known C failure.

## Independent semantic oracles

`expectations.json` supplies exit status, exact stdout, and trap kind where relevant. The prefix-width, two-field and distinct-type programs have hand-derived sums; call and write cases establish visible mutation; branches avoid indexing an empty array; inline instances must retain distinct owners. Trap pairs require overflow before a later index failure and index failure before a later overflowing addition. Empty-array indexing must still fail. The index-call fixture prints exactly once and mutates the element subsequently read. Reference fields must name their own arrays. These checks concern language behavior, not a copy of the optimizer algorithm.

Trap matching inspects only a line beginning `honk runtime error:` and classifies its message. A filename such as `overflow_before_index.honk`, another diagnostic, or a backtrace cannot satisfy an overflow expectation. Crashes, frontend errors, missing diagnostics, timeouts and any output mismatch fail.

## Coverage controls and actual validator

All native source runs enable `HONKC_OPT_STATS=1`. Positive prefix/field/type, trap-order, empty-index and inline-binder fixtures must report at least one validated group; call/write/branch/reference-field/index-call exclusions must report zero. No fixture requires an exact positive group count. Disabled runs set `HONKC_METADATA_REUSE=0`, require zero groups, and retain exactly the same source output/trap oracles. Group counts are coverage checks, not proof of semantic correctness or performance benefit. Other inherited HONKC_* controls are removed before running.

The validator suite sets `HONKC_METADATA_VALIDATION` on actual IR runs:

| Fixture | Mode | Required behavior |
| --- | --- | --- |
| prefix_widths | mutate | positive plans; reject corrupted producer, consumer, binder, type, region and order witnesses |
| distinct_fields | fields | positive plans plus real sibling-field rejection |
| distinct_types | cross | positive plans plus real cross-plan binder/type/region/spec rejection |
| call_mutation | empty | zero plans; mutating call still executes |
| write_mutation | empty | zero plans; direct write still executes |
| branch_empty | empty | zero plans; branch avoids empty indexing |

Each validator run also requires its source runtime oracle, group expectation, and exact `metadata validation: PASS` marker with no FAIL marker. Positive modes cannot pass on zero plans. The harness is the compiler's `honkc/opt/metadata_adversarial.honk`, invoked by its real semantic stage; no duplicated producer/checker or synthetic equivalent consumer is embedded in this runner. The current adversarial harness mutates Plan records, including valid foreign IDs. It does not claim reversible Core-AST topology mutation coverage.

The runner checks package hashes and requires every fixture to be listed. It fails an empty selected suite. `--timeout` bounds each invocation. Fixtures originated outside acceptance tests; no specification or global acceptance expectation is changed.

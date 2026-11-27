# Active enum discharge regressions

Run from any directory with an already-built compiler:

```sh
python3 honkc/proof/testdata/enum_discharge/run.py --honkc build/honkc
```

The runner derives the repository root from its installed location. Use `--repo-root /path/to/repository` when running an external copy. `--output /path/to/results.json` records diagnostics; `--timeout 30` bounds each case. It checks fixture/package hashes, requires every fixture to be selected, and exits nonzero if any case fails or times out. It does not build a compiler or run the global acceptance suite.

The 27 cases have source-derived expectations: 12 accepts and 15 rejects. `expectations.json` records each rationale and each reject's required diagnostic. A rejection passes only with compiler exit status1 and that diagnostic; parser/type errors or crashes do not substitute for an assertion, call-precondition, or discharge failure. File hashes are in `manifest.json`.

The matrix covers active and inactive tags, branch joins, explicit call contracts, settling parameter bodies, linear match binder ownership and transfer, nested variants with different predicates at the same field index, whole-enum replacement, and nested reference reads/writes including borrowed match payloads. The borrowed match cases use variable-mode `Token..`; fixed-mode payloads cannot be borrowed. True/false pairs pin behavior rather than merely checking that a diagnostic exists. Fixtures are formatted copies of the external v2 semantic matrix, whose 27 outcomes passed the staged compiler; expectations were established independently before those outcomes.

The uncontracted `whole_enum_param_true.honk` deliberately expects a discharge rejection under modular proof. The owned callee parameter must satisfy its active exit predicate. A true actual argument is not an unwritten callee precondition: the body neither requires nor establishes `returned`. `required_param_ok.honk` and `settler_param_ok.honk` show the two explicit valid alternatives. This interpretation differs from the existing global acceptance case `syn_discharge_requires_ok.honk`; that discrepancy is recorded, and neither acceptance files nor specification text are changed here.

These tests exercise compiler internals through its public `check` command. They do not derive expected outcomes from candidate acceptance, weaken false-predicate rejects, or depend on the original owner's diagnostic name/line after a linear move to a match binder.

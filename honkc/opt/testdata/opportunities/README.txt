Compile-only optimization-query component tests

Run from any directory after installation in honkc/opt/testdata/opportunities:
  python3 run.py --honkc /absolute/path/to/honkc
Optional: --repo-root DIR (--root alias), --out FRESH_DIR, --timeout SECONDS.
--compiler is an alias for --honkc. Repository defaults to script ancestors,
then current directory. Output defaults to a fresh system temporary directory.
Runner writes only output files. No source or acceptance tests are changed.

Eight cases, two invocations each: standalone, loop, deferred globals, invalid
frontend source, no rows, effectful unsupported arm, 260 copied arms (exact256
output cap), and generated quoted/backslash path. expectations.json documents
assertions; run.py checks schema, counts, exact IDs, deterministic output,
unsupported versus refuted, and deferred-stage/profitability caveats.
Timeouts record partial output and fail the case; results.json is saved after
each invocation, including failures. Two identical timeouts never pass repeat
checks. No input main runs: only `opt-obligations --json` is invoked.

The loader normalizes backslash to slash. Generated path test creates identical
literal and normalized paths, and checks decoded JSON against normalized source
identity. Quote escaping is tested; literal-backslash JSON serialization is NOT
independently tested by this package. Existing cli::json_str is unchanged. No
bootstrap unit is injected into the repository or compiler export.

Query success is not full compilation validity: globals, embed resolution and
deferred claims are not evaluated. A deferred global abort may legitimately
produce opportunity records. Diagnostics cannot authorize compiler rewrites or
be inserted as trusted facts. Static field-use/count/loop-depth evidence is not
measured hotness or speedup. This package does not test a generic proof solver.

Underlying query v2 evidence: all16 invocations +8 determinism checks passed in
/srv/ci/honk-native-goose/opt-obligations-v2-probes/results.json
SHA256:51b6e24d02e6bce3b544164e70ff28dbab1cbcbbe1096a2722bd6c90868449fa
Compiler SHA256:6a83c1419e0f01f90ff2e85bf791cc58e4f663bdbc3eb7e6866b53c4af5be419
Literal-backslash helper unit was not requested in that run. The installed
runner also passes all16 invocations and8 determinism checks using inferred
repository discovery and --honkc; evidence is recorded in
/srv/ci/honk-native-goose/opt-obligations-v2-integrated/results.json.
Timeout recording is defensive handling, not exercised by these successful runs.

# Relative-store probes

- [Runtime runner](run.py)
- [Compile-only query runner](query.py)
- [Core checker component](../../non_null_reference_test.honk)
- [Cases and execution oracles](cases.json)
- [Semantic checker](../../non_null_reference.honk)
- [IR binding checker](../../../be/lower/non_null_store.honk)
- [Opt-in populated corruption checks](../../../be/lower/non_null_store_adversarial.honk)

```sh
python3 honkc/opt/testdata/relative_store/run.py --honkc /path/to/candidate --baseline-honkc /path/to/source-base --out /fresh/output
```

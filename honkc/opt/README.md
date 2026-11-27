# Optimization index

```sh
honkc opt-obligations --json program.honk
```

## Query

- [Query driver](../driver/stage_opt_query.honk)
- [Payload-copy opportunities](copy_opportunity.honk)
- [Relative-null opportunities](relative_opportunity.honk)
- [Payload-copy query runner](testdata/opportunities/run.py)
- [Relative-null query runner](testdata/relative_query/run.py)

## Expanders and checkers

- Metadata: [layout](metadata_layout.honk), [producer](metadata_make.honk), [checker](metadata_check.honk), [pass](metadata_pass.honk)
- Stride: [layout](stride_layout.honk), [checker](stride_check.honk), [pass](stride_pass.honk)
- Relative null: [Core plan and checker](relative_null.honk), [lowering](../be/lower/relative_null.honk), [event transport](../be/opt/zero_eq.honk), [guard consumer](../be/opt/zero_guard.honk)
- Select: [constant consumer and checker](../be/opt/fold_select.honk), [dominated-use consumer](../be/opt/select_uses.honk), [dominated-use checker](../be/opt/vselect_uses.honk)

## Internal checks

- [Metadata adversaries](metadata_adversarial.honk)
- [Stride adversaries](stride_adversarial.honk)
- [Relative-null adversaries](relative_null_adversarial.honk)
- [Zero-guard component](../be/opt/zero_guard_test.honk)
- [Select component](../be/opt/fold_select_test.honk)
- [Dominated Select-use component](../be/opt/select_uses_test.honk)
- [Metadata runner](testdata/metadata_reuse/run.py)
- [Stride runner](testdata/stride_reuse/run.py)
- [Relative-null IR runner](testdata/relative_null/run.py)
- [Relative-null native runner](testdata/relative_null/native.py)
- [Saved-local runner](testdata/saved_relative_null/run.py)

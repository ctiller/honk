"""Each testdata runner land.py runs: the argv lists it runs with after
`python3 <run.py>`, one run per list, with {honkc}, {out} (a fresh directory
per run), {root} (the repository) and {honkfmt} (honkfmt, built with honkc)
substituted. A runner under honkc/**/testdata/ missing here is reported."""

RUNNERS = {
    "honkc/bce/testdata/format_capacity/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/bce/testdata/overflow/run.py": [
        ["--honkc", "{honkc}"],
        ["--honkc", "{honkc}", "--x64"],
    ],
    "honkc/bce/testdata/signed_division/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/be/testdata/a64/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/atomic_init/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/atomic_ops/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/checked_reduction_width/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/conditional_reduction/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}", "--expect", "candidate"],
    ],
    "honkc/be/testdata/float_wrap/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}", "--expect", "candidate"],
    ],
    "honkc/be/testdata/fmap/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/lane_forward/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/packed_float/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/packed_forward/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/packed_span/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/pool_null/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/be/testdata/stack_budget/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/be/testdata/vector_m2r/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/core/testdata/atomic_adds/run.py": [
        ["--honkc", "{honkc}", "--backend", "x64"],
        ["--honkc", "{honkc}", "--backend", "c"],
        ["--honkc", "{honkc}", "--backend", "ir"],
    ],
    "honkc/core/testdata/contract/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/core/testdata/facts/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/core/testdata/pieces/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/cg/testdata/evaluation_order/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/cg/testdata/value_semantics/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/driver/testdata/dstack_alloc/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/driver/testdata/fuzzgen_owned/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/driver/testdata/levels/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/driver/testdata/build_outdir/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/driver/testdata/fix_evidence/run.py": [
        ["--honkc", "{honkc}", "--honkfmt", "{honkfmt}"],
    ],
    "honkc/front/testdata/loader_current_dir/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/front/testdata/source_spans/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/front/testdata/spec_twin_loops/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/le/testdata/global_initializers/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/le/testdata/handler_member_names/run.py": [
        ["--honkc", "{honkc}", "--backend", "x64"],
        ["--honkc", "{honkc}", "--backend", "c"],
        ["--honkc", "{honkc}", "--backend", "ir"],
    ],
    "honkc/le/testdata/handler_parameters/run.py": [
        ["--honkc", "{honkc}", "--backend", "x64"],
        ["--honkc", "{honkc}", "--backend", "c"],
        ["--honkc", "{honkc}", "--backend", "ir"],
    ],
    "honkc/le/testdata/member_restatements/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/le/testdata/overload_rows/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/opt/testdata/aggregate_pack/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}", "--expect", "candidate"],
    ],
    "honkc/opt/testdata/global_scalars/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}", "--expect", "candidate"],
    ],
    "honkc/opt/testdata/metadata_reuse/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/opportunities/run.py": [
        ["--compiler", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/relative_null/run.py": [
        ["--honkc", "{honkc}", "--baseline-honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/relative_query/run.py": [
        ["--honkc", "{honkc}", "--baseline-honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/relative_read_query/run.py": [
        ["--compiler", "{honkc}", "--baseline", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/relative_store/run.py": [
        ["--honkc", "{honkc}", "--baseline-honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/saved_relative_null/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}", "--native"],
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/opt/testdata/stride_reuse/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}", "--validation"],
    ],
    "honkc/proof/testdata/enum_discharge/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/proof/testdata/forall_binders/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/proof/testdata/ref_writes/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}"],
    ],
    "honkc/tc/testdata/block_function_lends/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/call_tyargs/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/callee_empty_joins/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/callee_empty_slots/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/captured_parameter_lends/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/const_append/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/constant_types/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/cycle_reads/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/default_field_identity/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/default_type_arguments/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/bare_breaks/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/effect_defaults/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/format_hooks/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/exclusive_escape/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/exclusive_lends/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/function_value_results/run.py": [
        ["--honkc", "{honkc}", "--backend", "x64"],
        ["--honkc", "{honkc}", "--backend", "c"],
        ["--honkc", "{honkc}", "--backend", "ir"],
    ],
    "honkc/tc/testdata/fixed_from_variable/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/tc/testdata/global_extents/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/handler_lifetime/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/tc/testdata/holder_reset/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/init_order_constants/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/local_type_scopes/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/linear_pointee_copies/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/long_returns/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/method_receivers/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/mixed_string_branches/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/name_meanings/run.py": [
        ["--honkc", "{honkc}", "--backend", "x64"],
        ["--honkc", "{honkc}", "--backend", "c"],
        ["--honkc", "{honkc}", "--backend", "ir"],
    ],
    "honkc/tc/testdata/nominal_defaults/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/nominal_lexical/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/optional_branch_context/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/owned_parameter_moves/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/owner_relay/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/restated_types/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/scalar_ref_holders/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/self_array_holders/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/temporary_shapes/run.py": [
        ["--honkc", "{honkc}"],
    ],
    "honkc/tc/testdata/uncalled_rows/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/variant_branches/run.py": [
        ["--honkc", "{honkc}", "--repo", "{root}", "--out", "{out}"],
    ],
    "honkc/tc/testdata/whole_array_borrow/run.py": [
        ["--honkc", "{honkc}", "--out", "{out}"],
    ],
}

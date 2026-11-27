Bounded native leaf inliner component fixtures. Run from the repository root:

honk0 run honkc/be/ir/cfg_test.honk -- honkc/be/testdata/opt/inline_component/*.clif
honk0 run honkc/be/ir/inline_test.honk -- honkc/be/testdata/opt/inline_component/*.clif
honk0 run honkc/be/opt/inline_validate_test.honk -- honkc/be/testdata/opt/inline.clif honkc/be/testdata/opt/inline_component/*.clif
honk0 run honkc/be/ir/inline_pipeline_test.honk -- honkc/be/testdata/opt/inline_component/*.clif
honk0 run honkc/be/opt/test.honk

Require the printed zero-failure summary as well as process exit status.
The relocation and direct expansion components check interpreter outcomes and
structural validators, including deliberately corrupted transformations.
The pipeline component additionally checks full-shape/full-inlined directives
after optimizer cleanup. Function facts and fact-bearing entry parameters or
Call results conservatively exclude production inlining. Direct expansion
still tests exact fact copying. Other directives describe expected direct
expansion and are checked by inline_test. Native source regressions use
honkc test --backend x64; interpreter components alone are not native tests.

The production pipeline uses upstream's 48-instruction callee limit and
2000-instruction caller growth budget, supports slots and nested direct calls,
and runs before scalar cleanup and vectorization. The leaf component still
checks its stricter 32-instruction, six-block eligibility independently.
Production retains calls carrying function, parameter, or result facts whose
dynamic assertion points would otherwise disappear during cleanup.

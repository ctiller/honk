Store-forwarding component tests
================================

Run from the repository root with a built honk0 (replace its path if needed).
The test runner imports the candidate optimizer modules from this checkout.
The ordinary optimizer directory runner does not recurse into this directory.

Command:

    build/honk0 run honkc/be/opt/sfwd_test.honk -- \
      honkc/be/testdata/opt/sfwd_component/negative_alias.clif 7 negative \
      honkc/be/testdata/opt/sfwd_component/negative_call.clif 7 negative \
      honkc/be/testdata/opt/sfwd_component/negative_dom.clif 7 negative \
      honkc/be/testdata/opt/sfwd_component/negative_extension.clif 7 negative \
      honkc/be/testdata/opt/sfwd_component/negative_loop.clif 7 negative \
      honkc/be/testdata/opt/sfwd_component/negative_overlap.clif 7 negative \
      honkc/be/testdata/opt/sfwd_component/negative_path.clif 7 negative \
      honkc/be/testdata/opt/sfwd_component/negative_type.clif 7 negative \
      honkc/be/testdata/opt/sfwd_component/positive_block.clif 7 positive \
      honkc/be/testdata/opt/sfwd_component/positive_disjoint.clif 7 positive \
      honkc/be/testdata/opt/sfwd_component/positive_loop.clif 7 positive \
      honkc/be/testdata/opt/sfwd_component/positive_nan_payload.clif 0x7fc12345 positive \
      honkc/be/testdata/opt/sfwd_component/positive_negative_zero.clif 0x80000000 positive \
      honkc/be/testdata/opt/sfwd_component/positive_offset.clif 7 positive \
      honkc/be/testdata/opt/sfwd_component/positive_trap.clif trap:user1 positive

Expected summary: 15 cases, 0 failures.
Require this summary as well as a successful process status; a host runner
may not propagate a program return value to its own process exit code.

Each triple provides a fixture, an independent expected I64 bit pattern
or trap name, and whether production forwarding should occur. The runner
interprets the original and rewritten IR, verifies the result, validates
the rewrite snapshot, and tests malformed witness/output rejection.
Negative cases additionally force an illegal first-store/last-load witness.
A pair may lie in two blocks: positive_block (the store's block jumps to
the load's) and positive_loop (a loop that only reads between them, and
in it) forward; negative_dom (the store on one arm only), negative_path
(another store on one path between) and negative_loop (the loop stores
after its load) do not, and their forged pairs are rejected.
Positive cases test duplicate/odd/reversed witnesses; changed kept store
value/address/type; a synthetic substitution cycle; and unclaimed mutation
with an empty witness. Negative zero and NaN are checked as raw bits.

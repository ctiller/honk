# Errata

Known defects in this design and in the acceptance cases (`tests/`) that a
review found and let land ([review.md](../rules/review.md#the-verdict)).
Each entry names where the defect is, what is wrong, and the evidence (the
statement or case it contradicts, or the program that shows it), and the
fix when one is known. A case or passage listed here is not evidence for
its claim until the entry is gone. A change that fixes an erratum deletes
its entry, and its review checks the fix.

## Cases

* `tests/lifetimes/format_slice_ref_slots.honk:44`: `-> append const
  i64[:][>..]&` does not parse (§14 allows one right); write `append (const
  i64[:])[>..]&` (§2.4).
* `tests/errors_tc/slice_ref_readonly_slot_global.honk`: `q = buf[1..]`
  stores a slice rooted at main's local `buf` into the global `g.f`, which
  also breaks the depth rule (§9.2) at 16:44, so the rejection has two
  causes; its comment calls the `let` a "`const` global".
* `tests/errors_tc/growshrink_slot_whole_readback_pop.honk`: `e` is taken
  through `tops[0][1]`, so the claim that a read-back of `tops[0]` is exactly
  `scratch` is not exercised.
* `tests/errors_tc/holder_arg_class_copy.honk`: rejects only for main's
  `excl s` lend while `view` is live (§5.1, §9.6); wrap's copy plays no part,
  and main is that of `holder_arg_passed_on`.
* `tests/errors_tc/inpool_null_nested_read_init.honk`: the block is no longer
  in a global initializer, so its name and claim are gone.
* `tests/errors_tc/inpool_readback_ambiguous.honk`: the oracle needs a
  read-back from an instance pool to be inexact, which §9.5's read-back rules
  2 and 6 do not say.
* `tests/errors_tc/for_sequence_param_pair.honk` and
  `for_sequence_param_pair_growonly.honk`: a plain two-argument conflict with
  no `for` claim; the counterpart should be `shrink_class_pairs`.
* `tests/errors_tc/shrink_function_value_run_again.honk` and
  `shrink_function_value_same_name_running.honk`: reject for the block's
  excl capture passed beside the array (§9.6), not for what their names
  claim.
* `tests/errors_tc/shrink_readback_root.honk`: a freeze test with no
  read-back, citing §9.5; its counterpart `readback_writable` has no excl.
* `tests/errors_tc/struct_literal_field_readback.honk`: its counterpart
  `static_view_readbacks` is not a neighbour; `temporary_readbacks` is.
* `tests/errors_tc/shrink_copy_readback_caller.honk`: the comment says the
  follow "cannot tell", which `class_copy_carried` accepts; the rejection
  rests on main's own recorded store (§9.5 read-back rule 3).
* Vacuous parts: `growshrink_slot_reads`'s `visit` has no shrink;
  `stdlib_os_dirs`'s `kept` is never passed; `param_defaults`'s atomic
  `counter` no longer exercises defaults.

# Errata

Known defects in this design and in the acceptance cases (`tests/`) that a
review found and let land ([review.md](../rules/review.md#the-verdict)).
Each entry names where the defect is, what is wrong, and the evidence (the
statement or case it contradicts, or the program that shows it), and the
fix when one is known. A case or passage listed here is not evidence for
its claim until the entry is gone. A change that fixes an erratum deletes
its entry, and its review checks the fix.

## Design

* §14.1: `usestmt` is defined but `stmt` does not list it, so the grammar
  never reaches the `use` statement §4.1 and the `use` note describe. Fix:
  list it in `stmt`, reached only inside a `by` block.
* §4.5: "(§7.5)" and "resizable arrays, §3.3" mean language sections but
  read as design numbering. Fix: "language §7.5", "language §3.3".
* §4.4: says both demands on `gen` are "stated over its choice tape in
  §4.5", but §4.5 states a parameterized, non-`Fuzz` generator's demands over
  its parameters, and a total mutator's retraction comes from the mutator.
  Fix: "stated in §4.5".
* §4.5: `Arbitrary` of a type with no values (an empty enum, as in
  `tests/typing/const_for_arm_tails.honk`) is not covered. Fix: a type with
  no values discards.
* §4.5: a generator's parameters are drawn with `Arbitrary`, which takes no
  references or slices, so `fuzz(mutate_bytes)` (a slice parameter) is
  unspecified. Fix: extend the pointee rule to generator parameters.

## Cases

* `tests/globals/global_init_effect_reject.honk`: its comment says every
  capability a function the initializer calls uses must be handled by a
  `with` inside it, but §11.1 excepts `Check` and `Abort` (an initializer
  calling `fn pick(i: i64) -> i64 / {} { let a: i64[3] = [7, 8, 9]; a[i] }`
  leaves `Check` unhandled and is valid). The oracle still follows. Fix: add
  "other than `Check` and `Abort`" to the comment.
* Rejection columns off the token their message names (the column should
  be the named token's; honk0's spans likely need the same fix):
  `tests/coverage/syn_caret_index.honk` (14:18 is `]`; the `^` bound is
  14:16), `tce_literal_unknown_field` (14:26 is the value; field `c` is
  14:23), `syn_fstr_unknown_escape` (13:11; `\q` is 13:14),
  `syn_fstr_x_escape` (13:11; `\x` is 13:14), `syn_fstr_empty_hole` (13:11;
  `{}` is 13:14), `tcf_generic_variant_missing` (13:13 is `.`; variant `C`
  is 13:14), `tcf_generic_variant_non_adt` (13:13 is `.`; `T` is 13:12),
  `tcf_match_float_scrutinee` (13:23 is `match`; the `f64` value `d` is
  13:29).

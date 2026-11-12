# Errata

Known defects in this design and in the acceptance cases (`tests/`) that a
review found and let land ([review.md](../rules/review.md#the-verdict)).
Each entry names where the defect is, what is wrong, and the evidence (the
statement or case it contradicts, or the program that shows it), and the
fix when one is known. A case or passage listed here is not evidence for
its claim until the entry is gone. A change that fixes an erratum deletes
its entry, and its review checks the fix.

## Design

* Tools §7.6: "or that expects a proof to be checked, is not run by
  `honk0`" contradicts testing.md, which lets `honk0` skip only cases whose
  command or options §7.6 leaves out, and no frontmatter key tells a runner
  which cases expect a proof to be checked. Fix: a criterion by command or
  options, or a testing.md change.
* Tools §7.5: "the modules of their own package they import" leaves direct
  versus transitive imports open, and "in source order" does not order lines
  across files (§7.2 does, for diagnostics).
* Tools §7.1 `check` "prints nothing when they pass" contradicts §7.2's
  warnings on standard error. Fix: "prints nothing on standard output".
* Proofs §4.5: "owes the generator demands of `{ gen(Arbitrary<S>()) }`"
  leaves `S` outside `Arbitrary`'s domain for a reference or slice parameter
  (`mutate_bytes(s: const u8[:])`).
* Tools §7.1 `build foo` with no file `foo`: whether the default output
  equal to the input is a usage error (2) or an unreadable input (1) is not
  ordered.
* Tools §7.6: "whose command or options fall outside this subset" leaves
  open whether a command or option §7.1 never names (as in
  `tests/tools/usage_error.honk` and `bad_option.honk`) falls outside it.
  Fix: "whose command or options are §7.1's that this subset leaves out".
* Language §10.5: checkfree is judged on exactly the listed discharges, which
  leave the check on `q[qh]` under `while qh < q.len` with no `0 <= qh` guard,
  so `tests/optimizer/checkfree_bfs.honk` (ok) is contradicted (open question
  F18).
* Language §4.2's plain initializers name no field read or `as!`, yet
  `tests/codegen/named_init_order.honk` reorders `c: p.b, a: p.a` and
  `tests/coverage/tce_reorder_unchecked_cast.honk` reorders `a: x as! i32`
  (open question F12).
* Language §14.1: with a type named `by` (a contextual keyword),
  `return by { ... }` derives two ways, and the disambiguation list does not
  settle it.
* Language §11.1's duplicate-declaration rule leaves duplicate programs,
  named proofs, and capability members unaddressed.

* Targets §5.1, testing.md: `honki` judges proof-phase rejections "with the
  reference checker", which decides no proofs; nothing in the reference gives
  those 256 verdicts.
* Targets §5.3: a compiled outcome is always one `honki` gives, yet rewrites
  may remove a `Check` behind a `sorry`, `fuzz`, or admitted obligation, which
  may be false.
* Targets §5.1: no outcome for `exit(code)` (language §9.3), and the trace
  carries no exit status, though cases compare `exit`.
* Targets §5.1: `Check::stack` depends on §10.4's stack budget and per-target
  frame constant, which no `honki` run parameter fixes.
* Targets §5.3: nothing relates a backend's `ExecFn` to the `Fn` its
  `requires` is over.
* Targets §5.3: "not yet proven" states status in a design document.
* testing.md "Adequacy": "every mutant fails some case" cannot hold for
  mutants the acceptance contract cannot observe (an inlining budget).
* testing.md "Baselines": whether `honki`, which has no baseline yet, counts
  among "every other implementation" for `shared` is open.
* `honkc/README.md`, `stdlib/README.md` link `ExecFn` and `lower` to §5, not
  §5.3.

## Cases

* `tests/coverage/tcc_call_forms_ok.honk`: `var r .= xs; r = run() { [2, 3] };`
  whole-assigns through an unmarked borrow, which grants only append
  (language §9.6), and whole assignment needs `excl`; honk0 accepts it, and
  `var r .= xs; r = [2, 3];` too. It is the counterpart of
  `tcc_unknown_member_on_enum`, `tcc_unknown_member_on_variant`,
  `tcc_return_extra_value` and `tcc_literal_param_second_join`. Fix: an
  `excl` lend in the ok case, a reject case for the unmarked one, and those
  counterparts re-pointed.
* `tests/coverage/eff_index_borrowed_pool.honk`: `with g = Arena(excl a)`
  lends `excl` to the handler parameter `nodes: append i32[>..]&`, an excl
  lend to a non-excl destination (language §9.6, Lending); honk0 rejects
  that for function parameters but not handler parameters. It is the
  counterpart of `eff_index_borrowed_pool_other_reject`. Fix: lend `a`
  without `excl` (or declare the parameter `excl`), and a reject case.
* `tests/coverage/syn_tyargs_dot_without_brace.honk`: `i64` is an
  identifier (§2; `i64.min` appears in §6.2), so the first error is at the
  `.` (column 19), not column 15; honk0 also rejects `let o = i64.max;`.
* `tests/coverage/tcc_cycle_forward_count.honk`: `return g(n - 1);` at
  16:5 already returns one value from the two-result `f`, which §7.2
  reports first.
* `tests/coverage/eff_qualified_call_local_same_name.honk`: `import os;`
  before `namespace m;` is a parse error (§14 `module := namespace?
  topdecl*`, §11.1). Fix: the namespace first.
* `tests/coverage/cgn_eq_resizable_enum_members.honk` line 34:
  `return R { n: n, e: T.Many { xs: xs } }` puts a non-fixed local in a
  value field, an error under §4.1 (only the return itself moves); honk0
  rejects `let s = S { xs: xs }` but accepts this inside `return`.
* `tests/coverage/tcf_return_param_self_relative_copy.honk` rests on
  "return p copies it", but §4.1 never copies non-fixed values implicitly.
* `tests/coverage/eff_index_pool_generic_local_reject.honk`: `xs` is never
  declared, yet the expected message says "xs is a local array".
* `tests/coverage/tcc_cycle_forward_types.honk`: §6.3 has no conversion
  from `u8[>..]` to `i64[>..]`.
* `tests/coverage/tce_size_float_constant.honk` also reads the later global
  `F` before its initializer (§11.1).
* `tests/coverage/tcc_become_branch_of_locals.honk`: the expected column
  is the `if`'s, not `a`'s.
* `tests/coverage/eff_call_before_local_same_name.honk`: its comment omits
  that calls bypass variables (§11.1: "in call expressions, resolution
  bypasses variables").
* `tests/coverage/tce_fill_count_function_len.honk`: its comment calls
  `main` a function; it is a program.
* Counterparts unrelated to their case: `tce_limited_literal_into_integer`
  names `utf8_bom`; `tcf_varint_ref_param_assign` and
  `tcf_varint_ref_param_compound` name a case with no `varint`.
* `tests/errors_tc/init_order_capacity.honk`, `init_order_relative.honk`,
  and `init_order_variant.honk`: each expects a reordered named initializer
  to be rejected, but §4.2 now counts its initializers (names, literals,
  including `f"..."`) as plain, so the reorder is allowed.
* `tests/coverage/syn_hex_no_digits.honk`: its comment quotes §2.2 as
  "Integer: decimal and `0x` hex", which no longer reads so.

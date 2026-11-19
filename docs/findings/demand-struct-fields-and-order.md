# Unchecked open struct field types, modes, and declaration order

`docs/design/04.4-demands-and-evidence.md` §4.4: a concrete struct
completing open declarations "must match or inherit their `root`,
`tracked`, and `discharge requires` markers (mismatching markers are a
compile error), declare every demanded executable field with the demanded
type ... (it may restate a demanded `spec` field with the same type, kept
once; a conflicting field mode or type is an error)".

`tests/proofs/demand_struct_markers_reject.honk` and
`tests/proofs/open_struct_declared_twice_ok.honk` cover markers and the
fold, with the open declarations written before the concrete struct. No
case covers:

* a demanded field the concrete struct declares with another type or
  mode: honki reports "field 'x' of struct S does not match its demand";
  honk0 and honkc accept `struct S { x: i64, .. }` then
  `struct S { x: bool }` (both `check` exit 0);
* a concrete struct written before its open declaration
  (`tracked struct S { x: i64 }` then `struct S { x: i64, .. }`): honk0
  and honkc accept it, judging a concrete struct written first only on its
  `discharge requires` (`crates/honk0/src/parser/proof_decl.rs`,
  `honkc/front/p0_mod.honk`, `check_demand_markers`); honki folds
  regardless of order. §4.4 and language §11.1 do not say whether
  declaration order matters.

Options: cases for a mistyped and a mode-changed demanded field (and the
implementations made to reject them); and either a sentence that the
order of open and concrete declarations does not matter, with a case
writing the concrete struct first, or one that requires the open
declarations first.

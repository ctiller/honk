# Checked relative-null truth

`docs/design/language/03.9-relative-references.md` makes zero the null encoding
for valid optional relative storage. The compiler uses only conditional zero
equivalence of the loaded reference and offset, never unconditional nonzero
origin+offset for arbitrary bits.

`honkc/opt/relative_null.honk` derives and independently checks exact final
spec/node/binder/type/instance/field identities and packed layout. The actual
lower field_at result must agree. `honkc/be/lower/relative_null.honk` checks the
original address/load/width/extension/origin/decode binding through fresh slots,
then mints a fact only at an admitted program tier. Evaluation occurs once.
Failure returns ordinary lowering or its already evaluated value. facts=none
bypasses before evaluation. No query JSON or source-origin key authorizes facts.

`honkc/be/opt/fold_select.honk` consumes singleton Range/URange or integer
constant conditions as same-type copies. Its Rw/Snap checker rechecks the chosen
arm, fact membership/kind/tier/value and unchanged function instructions,
operands, layout, slots (size/alignment), values and owned signature metadata.
Eager operand evaluation stays. Snapshot work is linear in this function only.
Shared fact contents remain immutable authority, not re-proved facts; this is
function-local validation, not whole-module preservation.

Limits: 256 requests, 32 prefix fields, 4096 Core nodes/depth128, 128 emitted
instructions and eight slot-forwarding steps. Unsupported layouts, pool/varint
encodings and complex/captured/global receivers fall back. Unsupported rewrites conservatively lose certificates.

`honkc/be/opt/fold_select_test.honk` checks 182 cases, including 47 populated
forgeries. `honkc/opt/testdata/relative_null/README.md` describes real-witness,
null/present, width, dereference, trust and consumption probes. Acceptance/spec
expectations stay. Instruction removal establishes no benchmark speedup.

## Saved-local event and SSA transport

Ordinary matching typed Dot loads can retain a compiler-owned ZeroEq event
binding the exact Core/field/layout and emitted address/offset/decoded result
to a function/body generation. Original evaluation and decoding remain. The
textual IR parser and diagnostic JSON cannot mint this event.

Earlier passes explicitly retain independently validated surviving result
identities or invalidate events. The mem2reg boundary captures current-function
Value/slot/function metadata, reachable old Fact chains, and directly referenced
signature payloads before production. Hash deduplication stays local to these
roots; no recursive callee traversal or repeated whole-module scan. Existing
metadata remains exact except independently removed Load results become Undef
with facts=-1, slots can become size0, Values can relocate, and validated new
parameters/constants can append. All aliases publish only after full independent
mem2reg checking; any failure clears aliases and invalidates event authority.

The ordinary checker also rejects changed uses of a retained Load-to-Bitcast:
checking its source alone never licenses unrelated aliases for its result.

The guard consumer derives Brif or guard-used Eq/Ne-with-literal-zero rewrites,
checks event tier/generation/endpoints/dominance against its before snapshot,
and independently validates exact changed operands and all other instructions,
edge arguments and function metadata. It preserves the decoded value needed
for dereferences and recursive calls. Facts-none bypasses mint and consumption.
New phi endpoints, uncertain aliases, generation/definition mismatches, failed
validation and unsupported later passes invalidate events. Unrelated phis can
remain. Request capacity stays256; mem2reg runs at most four rounds.

`honkc/be/opt/zero_guard_test.honk` covers94 cases including populated consumer,
map, mutable payload, removed-load-transition and retained-cast forgeries.
`honkc/opt/testdata/saved_relative_null/README.md` describes real typed compiler
probes requiring successful transport/consumption and exact trust-none controls.
This interface is bounded proof expansion/checked consumption, not a general
solver. Guard rewriting and static opportunities establish no measured speedup;
null-masking decode can remain for branch-dominated recursive arguments.

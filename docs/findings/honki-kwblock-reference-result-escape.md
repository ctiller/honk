# honki accepts dangling reference results broken out of `block { ... }`

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Branch values and Return) requires every branch of a returned reference
value to outlive the function and its enclosing block. While plain block
tails are recorded in `Prog.blkown` and rejected (`tests/errors_tc/return_call_ref_result_block_reject.honk`),
`honki/check/refresult.honk` (`want_ref`) and `honki/check/leafroot.honk`
(`note_block_place_at`, `block_place_leaf`) traverse only `b.tail` on
`Block` nodes and ignore `break` values inside keyword `block { ... }`
expressions (`b.keyword`, checked in `honki/check/kwblock.honk`
`check_kw_block`), unlike `own_terms` in `honki/check/retterms.honk`
which walks `blk_break_terms`.

`honki check` accepts both direct and call-mediated escapes out of
`block { ... }`, and `honki run` traps with `honki: stuck` (exit 3):

```honk
import os;
struct Node { v: i64 }
fn pick_second(c: Node[>..]&, l: Node&) -> Node& { return l; }
fn bad(c: Node[>..]&) -> Node& {
    return block {
        var mine = Node { v: 7 };
        break pick_second(c, mine);
    };
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var xs: Node[>..] = [Node { v: 42 }];
    print(f"{bad(xs).v}");
}
```

The same escape is accepted when `block { ... }` sits inside a returned
`if` or `match` arm, or when `break mine;` is written directly.

Fix: record `Prog.blkown` on `Break` values leaving a keyword `block`
while their inner scopes are still live, check keyword-block `Break`
leaves in `block_value_escapes_ty` (`honki/check/leafroot.honk`) and
`want_ref` (`honki/check/refresult.honk`), and add rejection cases in
`tests/errors_tc/return_call_ref_result_block_reject.honk` or a sibling
case.

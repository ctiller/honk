# honki leaves a link undefined in a block whose captured local has no recorded owner

`docs/design/language/03.9-relative-references.md`, §9.2: a link in a
`slot_pool` builder block points within its pool. `honki check` stops
at 43:43 of `tests/optimizer/basecase_captures.honk` ("honki does not
define this yet: a relative reference whose location's root honki does
not judge yet"), as on these, each of which `honkc check` accepts
(`struct Node { depth: i64, left: Node&<u32>?, right: Node&<u32>? }`):

* in `main`, `var pool = slot_pool<Node> {};`, `let l .=
  pool.alloc_with() { Node { 1, null, null } };` then `let n .=
  pool.alloc_with() { Node { 2, l, null } };` (at `l`);
* in `fn build(p: slot_pool<Node>&, depth: i64) -> Node&`, `let l .=
  p.items.push(Node { depth, null, null });` then `return
  p.alloc_with() { Node { depth, l, null } };`; `l` a parameter instead
  is accepted.

A debugging build shows, for the first, `l` rooted nowhere: the call
reads `alloc_with`'s instance summary before that instance is checked,
and the round fails at the link first, so no round checks it
(`honki/check/retroots.honk` `check_settled` skips the failing body);
for the second, `honki/check/compown.honk` `exact_owner` refuses `p`, a
parameter's scope being mutable (`p .= q;` in a body runs), so `l`
records no owner for `relresult.honk` `upval_term`. In the case,
`let l .= build(p, depth - 1);` (base case `p.alloc_with()`) is rooted
nowhere alike.

Candidate fixes: check an instance whose summary a call reads first, as
`infer_result` checks a pending result; take a reference parameter its
function never rebinds as an exact owner.

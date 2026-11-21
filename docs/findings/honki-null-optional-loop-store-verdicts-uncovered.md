# A store through a null-declared optional a loop rebinds: verdicts no case pins

`honki/check/loopdest.honk` judges `x.f .= v` again at a loop's end when
`x` is a narrowed optional local on no binding's record where it is
checked (declared `= null`, or a copy of such a local) and the loop's
body rebinds that null-declared local, declared before the loop, with
`.=`: against the outermost root those rebindings give (language §9.2
Rebinding and loops: a read before a rebinding observes both roots;
§3.8). Only `tests/errors_tc/nested_fn_reused_reset.honk` pins it. With
`struct K { r: Cell&? }`, `var outer = K { r: null }; var h: K&? = null;`
and a `for` whose body declares `var loc: Cell[>..] = [Cell { key: 7 }];`,
honki now rejects, where main accepted, `let x = h; if x { x.r .=
loc[0]; } h .= &outer;`, also storing through `let y = x;`, in a `while`,
with the store in an inner `for` and the rebinding after it in the outer
loop, with the rebinding in `if i == 0 { }`, and followed by `break;`;
and in `fn f(kp: K&)` with `loc` declared before the loop, `if h { h.r .=
loc[0]; } h .= kp;`. Each needs a reject case. In `fn f(n: i64, kp:
K&)` whose loop body (declaring `loc`) is `let x = h; if x { x.r .=
loc[0]; } if n > 0 { f(n - 1, kp); } h .= kp;`, honki now reports the
store, where main reports the recursive cycle error at the call.

honki accepts, as main, such a body when `h` is rebound only by a nested
function it calls (`fn seth() { h .= &outer; }`), and when the store is
in a block literal the loop passes (`each() { j => let x = h; if x {
x.r .= loc[0]; } };`): both store into `outer` on the second pass. Only
a `.=` of a field through the optional (`honki/check/rebind.honk`
`rebind_slot`) is judged this way, and only a `.=` of the local itself
counts as its rebinding.

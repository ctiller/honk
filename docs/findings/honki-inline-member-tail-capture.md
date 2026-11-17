# Inline member tail calls reject enclosing locals

`docs/design/03-effects-and-lowering.md` §3.1 makes a `fn` member a
function body, and `docs/design/language/07.12-tail-calls.md` permits tail
arguments rooted in captured variables. This program should print `8`:

```honk
import os;
capability Read { fn get() -> i32; }
fn value(n: const i32&) -> i32 { n + 1 }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var n: i32 = 7;
    with Read { fn get() { become value(n); } } { print(f"{Read::get()}"); }
}
```

The reference checker at `660f230e` and with member tail-call completion
rejects `n` as rooted in the ending frame; `honk0 run` prints `8` and exits
0. The enclosing program remains active while this member ends.

`honki/check/tailcall.honk`'s `frame_free` must distinguish member-owned
locals from captured enclosing storage. Preserve rejection of references
to the member's own locals while accepting this capture.

# A capability written twice in a row

```honk
import os;
capability Pk {
    fn get() -> i64;
}
capability Each {
    fn each<{F: fn(i64) / { Pk }}>();
}
handler H(n: i64) for Each {
    fn each<{F: fn(i64) / { Pk, Pk }}>() {
        let _m = n;
    }
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    with H(4) {
        print("ok");
    }
}
```

The handler member restates its member's generic `F`, and its bound's row
writes `Pk` twice where the capability writes it once. honkc accepts it and
prints ok: it compares a restated bound's row as a set of capabilities, so
`{ Pk, Pk }` is `{ Pk }`. honki does not define generic members yet.

What the text says:

* `docs/design/03-effects-and-lowering.md` (effects §3.1, lines 23-24): "A
  function's signature states its unhandled **row** of capabilities after
  `/`".
* Lines 51-52: "A written row bounds its function: every capability the
  function uses and does not handle appears in it."
* Lines 60-62: "A **capability group** names a set of capabilities for rows
  ... A group in a row stands for its members; a group may name other
  groups."
* Lines 100-102: "A handler member may restate its member's generics,
  parameter types, result types, and contracts; what it writes must match
  the capability's exactly, rights included (language §9.6)."

The text doesn't say whether a row may name a capability twice, or, if it
may, whether `{ Pk, Pk }` is the same row as `{ Pk }`. A group already makes
a row name a capability twice in effect (`{ Grp, Pk }` with `Grp = { Pk, Qk }`).

Question: is a capability written twice in a row an error, or is the row the
set of the capabilities it names, so that `{ Pk, Pk }` and `{ Pk }` are the
same row and a restatement writing one for the other matches "exactly"?

# A slice escaping a branch-local array gets no rejection verdict

`docs/design/language/06.4-control-expressions.md` rule 7 and
`docs/design/language/09.2-roots-and-depth-check.md` Branch values forbid
a joined slice from outliving an array declared inside its branch.

Inside `program main(args: const u8[:][:]) / { Stdio, Foreign }`, with
`import os`, this must be rejected:

```honk
var a: i64[2] = [1, 2];
let s: i64[:] = if args.len > 0 {
    var b: i64[2] = [3, 4];
    b
} else { a };
print(f"{s[0]}");
```

`honki check` and `honki run` exit 2: "a slice viewing an array branch
that names no storage", from `honki/check/kwblock.honk` (`view_branch`).
The bootstrap compiler rejects the escaping root. Moving `b` beside `a`
and leaving only `b` in the branch makes the reference run print `3`.

Judge the branch tail's root before forming the joined slice and reject
its escape; retain the valid outer-scope neighbor. Add paired cases.

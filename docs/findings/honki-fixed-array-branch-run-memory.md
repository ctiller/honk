# honki run exhausts memory on a fixed array block branch joined with a literal

In `program main` (importing `os`, declaring `Stdio` and `Foreign`):

```honk
var name: u8[5] = "local";
let c = args.len > 0;
let s = if c { let z = 1; name } else { "none" };
print(f"{s}");
```

`honki check` accepts it; `honki run` grows past a 6 GB cap within 3 s and
is killed (exit 143), with no output. Language §6.4 rule 7
(`docs/design/language/06.4-control-expressions.md`) joins the branches as
a slice, so the run should print one branch's text. The likely place
is `honki/run/eval.honk`'s path for a non-place array branch.

Fix: evaluate the branch as the array its tail names; add an ok case.

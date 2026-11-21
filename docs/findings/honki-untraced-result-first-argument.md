# honki roots an untraced call result at its first deepest argument only

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
Merged values): a value that may come from several roots may be any of
them, and §5.1 rule 3 then rejects shrinking any while it is used.
`honki/check/retterms.honk` `root_term` reads a returned local assigned
from two parameters as untraced, and `honki/check/retroots.honk`
`call_roots` roots a call with an untraced term at the deepest argument
alone, the first of equal depths. honki accepts (`honki check` exits 0)

```honk
fn f(a: i64[:], b: i64[:], c: bool) -> i64& { var s: i64[:] = a; if c { s = b; } return s[0]; }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var x: i64[>..] = [1, 2];
    var y: i64[>..] = [3, 4];
    let r: i64& = f(x, y, true);
    y.clear();
    print(f"{r}");
}
import os;
```

and rejects it at `y.clear()` with `f(y, x, true)`. It needs a reject
case under `tests/errors_tc/`. Candidate fixes: trace a local's joined
parameter roots as each parameter's (`RS_PARAM`), or keep every argument
root of an untraced result, where a `let` can hold only two.

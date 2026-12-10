# A handler's `return … from` after a return it cancels fails at -O1 and -O2

The region's `return s` builds its value, then its `defer` aborts; the
handler of Abort::abort cancels that return and returns its own value
from f (effects §3.1, `docs/design/03-effects-and-lowering.md`; language
§6.6, §7.9, `docs/design/language/07.9-return-from.md`):

```honk
import os;
fn f(n: i64) -> i64[] / { Stdio } {
    with Abort {
        effect abort(msg) {
            var m: i64[>..] = [40];
            m.push(41);
            return m from f;
        }
    } {
        defer { abort("d"); }
        var s: i64[>..] = [1, 2];
        s.push(3);
        if n < 100 { return s; }
    }
    return [7];
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var a: i64[>..] = f(0);
    a.push(1);
    print(f"{a}");
}
```

honki prints `[40, 41, 1]`, as does honkc at -O0 on every backend. At -O1
and -O2 honkc's c prints `[171798691842]`, and x64 and ir crash (signal
11). It failed before the fix that takes a cancelled return's value back
too.

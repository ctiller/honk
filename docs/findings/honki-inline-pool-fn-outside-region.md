# honki rejects a link into an inline pool from a function declared before the with

`docs/design/03.7-capability-instances.md` specializes functions per
handler installation. `inline_pool` in `honki/check/instances.honk`
resolves the pool's local only for code inside the inline `with`'s
region, so with `capability Pool { fn nodes() -> append i32[>..]&; }`
`honki` rejects at `loc[1]` (`must point into Pool.nodes`), though `get` runs
only under the installation whose pool is `loc`:

```honk
var loc: i32[>..] = [3, 4];
fn get() -> i32 / { Pool } { let r: i32&<u32 in Pool.nodes> = loc[1]; r }
with Pool { fn nodes() { loc } } { print(f"{get()}"); }
```

The same `get` declared inside the region is accepted and prints `4`
(`tests/effects/pool_inline_own_local.honk`'s reading); `main`'s `honki`
accepted both. Fix: judge such a link per installation the function runs
under, and add the program as an ok case.

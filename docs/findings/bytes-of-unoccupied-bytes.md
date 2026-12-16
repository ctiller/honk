# What do `bytes_of` and `to_bytes` show for bytes no value occupies?

`docs/design/language/13-c-representation.md` (§13.2) gives a fixed-mode
enum the "tag followed by maximum payload storage", and `T[..k]` its length
"followed by k element slots". So a variant smaller than the largest, or a
`T[..k]` holding fewer than k elements, leaves bytes that belong to no value.

`docs/design/language/12-builtins-and-stdlib.md` (§12): `bytes_of(a)` is a
view "directly exposing the element region of `a`", and `to_bytes(a)` writes
"`a`'s packed layout (§13)". Both reach those bytes. No text gives their
value. §13.4 says only that reused data-stack memory "is not re-zeroed, as
uninitialized slots are unreachable by language construction rules (§5.3)".

```honk
enum E { Big { a: u64, b: u64 }, Small { x: u8 } }
fn vm(k: i64) -> E.. { ... }          // Big of all ones for 0, else Small { x: 7 }
fn fx(k: i64) -> E { let e: E = vm(k); return e; }
var xs: E[>..] = [];
for k in 0..3 { xs.push(fx(k)); }
xs[0] = fx(1);
for b in bytes_of(xs) { print(f"{b}"); }
```

After each `1 7`, honki and honkc's x64 backend print fifteen 0s; honkc's C
backend prints fifteen 255s.

For `struct L { v: u8[..4] }`, with `v` filled with 9s, popped down to one
element and pushed, honkc prints the old 9s in the three free slots on both
backends. honki stops there ("stuck").

Question: what do `bytes_of` and `to_bytes` give for such bytes: a fixed
value, any value, or is reading them an error?

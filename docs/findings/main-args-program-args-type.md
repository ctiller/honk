# main's `args` gets `program_args()`'s type, not its declared one

`tests/programs/main_args_forwarded.honk` (ok) passes `main`'s `args` to a
parameter `a: const u8[:][:]`, the type language §11.3 gives `args`. Both
compilers bound `args` by `let args = platform::program_args();` with no
type, so `args` took the prelude's `u8[:][>..]`, and a view cannot change
element constness (§9.5).

Resolved by option (b), in both compilers (`bind_main_args`, honk0
parser/fstr.rs and honkc front/p0_fstr.honk). `main` now starts with:

```honk
var args#own: const u8[:][>..] = [];
for args#each in platform::program_args() { args#own.push(args#each); }
let args: const u8[:][:] = args#own[..];   // the parameter's declared type
```

No program can write the hidden names. Every generated node takes the
parameter's line, and dumps and coverage treat all three statements as
generated. The case passes and is off both baselines.

A body that never names `args` gets no binding. The owner holds a data stack
for all of `main`, which broke two `GS_MAX_STACKS=1` cases
(tests/codegen/append_destination_storage.honk, named_init_inplace.honk).

Callers that took `args` as writable now fail. honkc's driver is fixed.
`honki/driver/main.honk` (`check_and_go(..., args: u8[:][>..]&, ...)`) and
`honkfmt/main.honk` (`run(args: u8[:][:])`) need `const u8[:][:]`, which
their owners must make.

Alternative not taken: (a) `program_args()` returns `const u8[:][>..]`, a
one-line prelude edit. Then `let args: const u8[:][:] = own[..]` needs no
copy loop and holds no extra stack. It is a stdlib change.

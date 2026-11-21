# honkfmt and honki treat `main`'s args as writable

Language §11.3 declares `program main(args: const u8[:][:])`. honk0 and
honkc used to give `args` the writable type of `platform::program_args()`
(`u8[:][>..]`, see `main-args-program-args-type.md`). Two programs rely
on that:

* `honkfmt/main.honk:128`: `fn run(args: u8[:][:])`, called with `args`.
* `honki/driver/main.honk:217`: `check_and_go(..., args: u8[:][>..]&, ...)`,
  which only reads it.

The honk0/honkc fix that gives `args` its declared type (branch
`main-args`, 1d0e485c7) makes `tests/programs/main_args_forwarded.honk`
pass in both compilers. It also makes honkfmt and honki fail to compile,
which fails the `enforce_honkfmt_clean` repo gate and the honki build.

The fix in each is one line, with no behaviour change, since both only read
`args`: `args: const u8[:][:]`. Scratch copies with that change build.
honkfmt formats as before. honki's suite gives 4507 passed, 2 unlisted
(unchanged).

Until their owners make those two edits, the `main-args` branch is held and
`main_args_forwarded` stays listed for honk0 and honkc.

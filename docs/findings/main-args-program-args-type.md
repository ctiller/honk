# main's `args` gets `program_args()`'s type, not its declared one

`tests/programs/main_args_forwarded.honk` (ok) passes `main`'s `args` to a
parameter `a: const u8[:][:]`, the type language §11.3 gives `args`
(`program main(args: const u8[:][:])`). honk0 and honkc both reject it:
"cannot pass u8[:][>..]& as (const u8[:])[:]" (17:14). Both list the case.

Both compilers bind `args` by inserting `let args = platform::program_args();`
at the top of `main`, with no type. `stdlib/prelude.honk` declares
`fn platform::program_args() -> u8[:][>..]`, so `args` takes that type.

A compiler-only fix does not work. Binding `args` with its declared type as
a view of that array is rejected: `u8[:][:]` does not convert to
`(const u8[:])[:]`. Element constness cannot change through a view, since
the view could then store a read-only slice into an array of writable ones
(§9.5).

Options:
* (a) `program_args()` returns `const u8[:][>..]`, a one-line prelude edit.
  The compilers then bind `args: const u8[:][:] = own[..]` from a hidden
  owner, and the case passes. stdlib edits are outside the honk0/honkc
  work, so this needs the stdlib owner or permission.
* (b) The compilers build a fresh `const u8[:][>..]` at `main`'s entry,
  copying each slice from `program_args()`. This needs no stdlib edit, but
  each compiler generates a loop.

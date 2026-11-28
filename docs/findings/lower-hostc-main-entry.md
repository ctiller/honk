# `05.6` leaves the `HostC` `main` entry's signature and meaning open

Targets §5.6 (`docs/design/05.6-targets-and-shaders.md`, handler table)
gives `HostC` the entry "C99 (`main` or `<ident>`, §7.11)" and applies
language §7.11 only to "`HostC` (non-`main`)". The root file's `main`
cannot be lowered without a cycle (§5.3), so the `main` entry is reached
by a program whose base name is `main` in a namespace (`program
tool::main`), which language §11.3 treats as any other program (flat
parameters, any result).

Unstated for such a `p` lowered to `HostC`:

* whether `p` must have the root `main`'s form (language §11.3: no
  parameters but `args: const u8[:][:]`, result `()` or `i64`), and how a
  flat parameter or another result would cross C's `main`;
* that an `i64` result becomes the process exit status and the command
  line reaches `p` as the root `main`'s does (language §11.3);
* whether `p` is an entry point for effects §3.6's defaults (so a row with
  `Stdio` must also name `Foreign`, as the root `main`'s must).

`honkc` lowers such a `p` with no parameters and a `()` or `i64` result,
as it compiles the root `main` (status from the result, defaults as for an
entry point), and reports any other `HostC` lowering as not implemented.

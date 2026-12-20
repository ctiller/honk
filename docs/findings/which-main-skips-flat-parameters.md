# Which `program main` is exempt from flat parameters?

`docs/design/language/11.3-programs.md` §11.3 says:

> The root file's `program main` is where execution begins (§11.1); any
> other program is built and run from Honk code

and of a program:

> Its value parameters are flat (§1.1) and have no defaults, except
> `main`'s, which the system supplies.

`docs/design/language/11.1-modules-and-globals.md` §11.1 says "an
imported module's global `program main` is ignored (undeclared,
unchecked)". A namespace's own `program main` is not global and not the
entry:

```honk
namespace own_main;
program main(args: const u8[:][:]) / { Stdio, Foreign } { }
```

(`tests/syntax/ns/own_main.honk`, imported by
`tests/syntax/namespaced_main_not_entry_ok.honk`.)

Question: does "`main`'s" exempt only the entry's parameters, or those of
every program named `main`?

honki (`honki/check/programs.honk`, program_params) and honkc
(`honkc/le/le_surface_checks.honk`) exempt every program named `main`, so
both accept `args` above.

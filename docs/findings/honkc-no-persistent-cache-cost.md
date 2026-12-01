# §7.1 leaves honkc no persistent cache, and `run` pays for it

Tools §7.1 (`docs/design/07.1-commands.md`): a command "writes only the files
the table names and removes any temporary files it makes". honkc used to
keep the compiled runtime, built programs and evaluated globals in a cache
that outlived the command (`$XDG_CACHE_HOME/honkc`, `$HOME/.cache/honkc`, or
`<temp>/honkc-cache`); with no environment variable read (the owner's ban)
and §7.1 as written, the cache is now the command's own and is removed when
it ends.

Measured on this host, `honkc run tests/control/defer_loop_break_assign_ok.honk`:
346 ms with the old persistent cache, 1550 ms with the per-command one (the
runtime object is compiled again by every command). honkc building itself,
two runs each on a shared, loaded host: 81 and 125 s before, 122 and 137 s
after. A suite run shares one cache across its cases.

Question: may a command keep a cache that outlives it (for example at a
fixed `<temp>/honkc-cache-<uid>`, content-addressed, never an input to its
outputs), as an exception to §7.1's "writes only the files the table names"?

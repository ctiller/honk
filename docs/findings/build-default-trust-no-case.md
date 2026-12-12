# No tool case can fix `build`'s default trust

`docs/design/07.1-commands.md`: `build` defaults to `--trust=verified`, an
error. `docs/design/07.6-honk0-subset.md`: honk0 always runs as
`--trust=unverified`. So `build p.honk` exits 1 and writes nothing under
honkc, and exits 0 and writes `p` under honk0. `docs/rules/testing.md` has
honk0 skip only cases whose command or options §7.6 leaves out, and this
command line names none, so `command: ["build", "{case}"]` has no oracle
both compilers meet. Every `tests/tools/build_*` case names `--trust=`;
only `verify/reference_gate.sh` checks the default, and a honkc whose
`build` defaulted to `unverified` would pass every acceptance case.

To decide: honk0 skips `build` cases that name no `--trust`
(`docs/rules/testing.md`, §7.6), or `honk0 build` without
`--trust=unverified` is an error too.

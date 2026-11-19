# `check` does not run fuzz discharges

`docs/design/07.1-commands.md` says that without `--admit`, `check`
checks proofs and runs `fuzz` discharges. `honkc check` (source at
`10094219`, Windows) of a file holding only

```honk
proof always_false(x: bool) x by { fuzz(); }
```

prints nothing and exits 0, though `x` is false for half its inputs;
`honkc generate-fuzzers` writes a fuzzer that fails it. No tool case under
`tests/tools/` runs `check` on a false fuzzed proof. Add one: this file,
`command: ["check", "{case}"]`, `exit: 1`, and a `stderr` naming the
proof.

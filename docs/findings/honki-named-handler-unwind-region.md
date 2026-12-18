# `honki` does not check a named handler's `unwind` against the installation region type

`docs/design/03-effects-and-lowering.md` §3.1 specifies: "In a named handler or
a capability's default (§3.6), `unwind e` is checked against the result type of
each region the handler is installed at, and the handler specializes per
installation (language §10.2)."

`honki/check/effects.honk` (`check_with_handler`) checks a named handler's
arguments at `with H(...) { ... }`, but does not check the handler's `unwind`
exits against `region`. Consequently `honki` accepts both bare `unwind` and
wrong-type `unwind` in a non-unit region:

```honk
handler H() for Abort { effect abort(msg) { unwind } }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    let v: i64 = with H() { abort("x"); 5 };
    print(f"{v}");
}
```

When executed, `honki` crashes with `honk runtime error: index -1 out of bounds
(length 1)` at `honki/run/effects.honk:97` (and accepts `unwind "oops"` in an
`i64` region when not taken). `honkc` rejects both (`expected a value of type
i64, got void` / `got const u8[:]`).

Fix: check each named handler's `unwind` expressions against the installation
`region` type in `honki/check/effects.honk` (`check_with_handler`), and add a
rejection case with a valid counterpart under `tests/effects/`.

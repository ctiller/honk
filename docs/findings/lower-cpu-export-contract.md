# CPU `lower(p)`'s §7.11 export contract in `05.6` has three ambiguities

Targets §5.6 (`docs/design/05.6-targets-and-shaders.md`) states:
"On `HostC` (non-`main`), `X86`, and `Aarch64`, specialized `p` and its base
`<ident>` obey language §7.11 (exporting `<ident>`; §7.11 bans apply, except
`const u8[:]` result); `X86`/`Aarch64` emit `gs_*`/`hk_*` externals on demand."

Two compilers can read this differently against language §7.11
(`docs/design/language/07.11-c-exports.md`) and §11.3
(`docs/design/language/11.3-programs.md`):

* **`const u8[:]` return:** §7.11 bans slice returns *except* `const u8[:]`
  (`const uint8_t*` with `int64_t *out_len`). "§7.11 bans apply, except
  `const u8[:]` result" can mean either (a) `const u8[:]` returns are allowed
  as in §7.11, or (b) `const u8[:]` returns are also banned on lowered
  `program`s because `p` releases its own stacks on return (§11.3).
* **Symbol uniqueness:** §7.11 forbids duplicate export symbols in a library.
  Because `p<...>` exports its unmangled base `<ident>`, `05.6` must state
  whether symbol uniqueness applies only within each single `lower(p<...>)`
  output (allowing `lower(p<1>)` and `lower(p<2>)` in one host program) or
  across the host program.
* **Stack lifecycle:** §7.11 exports require the C host to call
  `honk_init`/`honk_exit`, whereas §11.3 `program`s reserve and release their
  own stacks per `build`/`run`. `05.6` does not state whether calling exported
  `<ident>` manages `p`'s stacks per call or requires `honk_init`/`honk_exit`.

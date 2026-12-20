# `honkc`

* [Compilers and stages](../docs/design/06-bootstrap-roadmap.md)
* [Reference semantics](../docs/design/05-reference-semantics.md), [rewrites and `lower`](../docs/design/05.3-compiled-code-and-lower.md)
* [Proofs and the Lean kernel](../docs/design/04-proofs-and-lean-kernel.md)
* [Proof obligations through Lean and `honki`](proof/lean/README.md)

## Inputs and hidden options

honkc reads no environment variable (`honkc/gate/noenv.py`). The standard
library is `--stdlib <dir>` (default `stdlib`), the C compiler `--cc <cc>`
(default: the first of `cc`, `gcc`, `clang` that starts, spawned by name),
the temp directory `/tmp`, and caches live in a directory of the command's
own that it removes when it ends.

Options for debugging honkc, left out of the usage (cli_args.honk's
`debug_name`; each `--<name>` or `--<name>=<value>`, read by
`suite::debug_opt`):

| Option | Prints or does |
|---|---|
| `--opt-stats` | what be/opt and the semantic plans (and their validators) did, on stderr |
| `--opt-dump`, `--ir-dump` | the be/ir module after be/opt, after lowering |
| `--ir-tree` | the live specs as be/lower sees them |
| `--opt-verify-each` | be/ir's verifier after each be/opt step |
| `--zero-trace` | be/opt's ZeroEq events |
| `--ir-nocatch` | lowers once without catching a failed check, so it reports where |
| `--checks` | after bce, each built-in check that stays (stage_checks.honk) |
| `--facts` | once the level has chosen, each fact: proposition, derivation, tier, used or kept, position (stage_facts.honk; [CONTRACT.md](CONTRACT.md)); `--facts-break` breaks the table on purpose |
| `--time`, `--mem` | phase times; peak and current resident size per phase |
| `--x64-annot=<file>` | be/x64's per-instruction annotations (bench/x64annot.py) |
| `--validator-record=<file>` | `--backend x64`: what the validators reported of each function, as a Lean file `verify/lean/ModelComposition.lean` checks; honkc's own report, not a proof |
| `--x64-serial` | be/x64 makes every function's code in this process (no workers: driver/stage_x64_par.honk) |
| `--evidence-xcheck[=2]` | fix-evidence's cross-check against be/lower's checks |
| `--evidence-rule` | builds, checks and runs enforce the evidence rule (it is not yet on by default) |
| `--only=<text>` | `test --backend ir`: only paths containing text |
| `--frame-maps=<file>` | where each source local lives at every runtime call: be/ir's maps after be/opt, and with `--backend x64` the x86-64 maps at each call's return address (registers, frame offsets, constants or dead, per part), written to the file (be/ir/fmap.honk, be/x64/fmap_x64.honk), with `<file>.ir` (the lowered IR and its maps as text) and, for x64, `<file>.x64` (the x86-64 maps alone) and `<file>.o` (the object), which verify/fmap_check.honk checks and reads the program's locals by; the code made is the same without it |
| `--frame-base` | with `--frame-maps`: the maps of the run the others are compared with (verify/fmap_base.honk), at -O0: a map gives a local's slot even where no instruction has used it yet, and says where a call is in a local's initializer or out of its scope |
| `--spv-runner=<runner>`, `--spv-fuel=<n>`, `--spv-seconds=<n>`, `--spv-keep` | `--backend spv`: the Vulkan runner, a case bound, a time bound, keep the module |

The validators of the semantic plans (aggregate packs, global scalars,
metadata, stride, pool origin) and the non-null store audit run on every
`--backend ir`/`x64` lowering; one that fails makes the run fail. On the
interpreter every fact of a trusted tier is asserted as the program runs.
`build --backend x64 -o <exe>` keeps an x64 executable.

## Windows executables from x64

Use an x86-64 MinGW-w64 GCC with the [x64 driver](driver/stage_x64_win.honk).
On Linux, a compiler basename beginning with `x86_64-w64-mingw32-`
selects Windows cross-linking. On Windows x64 the driver expects
MinGW `gcc` or an explicit `--cc`. It emits an [AMD64 COFF object](be/obj/coff.honk)
and links the PE32+ executable against the Windows runtime. The linker
compiles the glue and runtime. Honk functions use the x64 backend.

```sh
build/honkc build --backend x64 -O1 --trust=unverified --no-debug honkc/main.honk -o build/honkc-pe
build/honkc-pe build --trust=unverified --backend x64 --cc x86_64-w64-mingw32-gcc -O0 --no-debug honkc/be/x64/pe_test.honk -o build/pe-test.exe
```

Run `build/pe-test.exe` on Windows. Expect `12375` and status zero.
The [DLL test](be/x64/pe_test.honk) mixes integer, pointer and floating
arguments, including two stack arguments. The [calling convention](demand/be_x64_isel.honk)
supports single-threaded programs with scalar and plain reference DLL
arguments. Worker threads, catch regions and by-value DLL aggregates
are unsupported. In a Windows checkout under WSL, run the
[linker checks](be/x64/pe_test.py) with
`python3 honkc/be/x64/pe_test.py --honkc build/honkc-pe`.
They require Windows executable interop and accept `--cc`.

## Trust

Everything above runs under `--trust=unverified` only: `--trust=verified`
(`build`'s default) refuses, since no lowering pass is proved against
`honki` (tools §7.1).

`build --trust=unverified --backend honki --reference-rt=<runtime> -o <exe>`
and `run --backend honki --reference-rt=<runtime>` (unverified too: an
interpreter is not a verified pass) use no lowering: the executable is the
reference runtime (`honkc/reference/main.honk`, built by `honkc build --trust=unverified -O0`),
which is the `honki` library, and the program's sources, so it gives
`honki`'s outcome by construction
([verify/ARCHITECTURE.md](../verify/ARCHITECTURE.md)).

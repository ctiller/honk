Active-variant iterator stride regressions

Basic invocation from the repository root:

  python3 honkc/opt/testdata/stride_reuse/run.py --honkc build/honkc

This runs 13 programs under C/IR/x64/A64 with stride reuse enabled and
HONKC_STRIDE_REUSE=0. Metadata reuse stays enabled in both modes. The compiler
must already be built; runs are serialized. Use --backends ir for a smaller
initial run, --case mixed_variants to select a fixture, --mode enabled or
--mode disabled for one control, and --out results.json to save evidence.
The repository root defaults to the installed script location; an external
package can pass --repo-root /path/to/checkout. --timeout bounds each run.

Add --validation to execute the compiler's actual stride_adversarial harness
on each native run. Positive fixtures require nonempty plans and a genuine
variable-tail metadata dependency. Original validate_loop must accept, forged
witnesses/dependencies must reject, and the real += AST corruption must be
restored and revalidated before executable lowering. The runner requires an
exact PASS marker, no FAIL marker, and positive nonzero check count with zero
failures. All other fixtures and disabled controls require the empty marker.
C does not consume these native plans; its enabled/disabled runs independently
check only the same source output and exit oracle.

Architecture and correctness boundary

The semantic pass inspects final typed/effect-lowered Core before byte IR.
It recognizes a complete owned-array For body containing only an owned scalar
accumulator += match(current_element). All concrete variants must be covered
once. Fixed primitive payload arms use actual tag plus payload size; one final
ULEB array tail may reuse its validated arm metadata to get the element end.
Unknown layouts, padding, multiple variable fields, calls, writes, exits,
defers, growth and rebinding retain original iterator-size lowering.

The native consumer preserves original head length/path reloads, cursor repair,
bounds and arithmetic checks, scope cleanup, and counter updates. It replaces
only the size scan at the original advance. Every normal arm establishes a next
pointer; state is scoped to the exact loop and restored across nested loops.
Variant payload identity may use the normalized fixed-mode Variant.adt, while
actual stored iterator elements must still be variable-mode enums. The
fixed_mode_storage fixture tests that distinction.

Independent outcomes versus optimization coverage

expectations.json records exact stdout, exit status, provenance, original
fixture hashes and hand-oracle rationale. Existing spec frontmatter is retained.
The five producer fixtures cover mixed layouts, element widths, growth,
continue and rebind. Seven separate iterator-contract review fixtures cover
unit/fixed/variable interleaving, growth, longer/empty rebind, continue, defer,
padding and two variable fields. fixed_mode_storage is a separate guard case.

Enabled native arm counts must be exactly3 for variant_extents, exactly3 for
mixed_variants, exactly2 for wide_tail, and0 for every other case. Disabled
native counts must always be0. Original metadata counts are also checked where
stated; stride-off does not disable metadata. These counts ensure the claimed
optimization or fallback actually executes. They do not replace independent
language-result oracles or constitute benchmark evidence.

Frontend errors, runtime traps, wrong outputs, missing/wrong coverage markers,
validator failure, timeout and empty suite all fail with nonzero runner status.
The runner verifies package hashes and lists every fixture exactly once. JSON
reports retain executable/source hashes and full command/stdout/stderr per run.
No global acceptance test or specification expectation is changed by this
compiler-internal regression package.

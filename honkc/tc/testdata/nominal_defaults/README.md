# Nominal default arguments

Run `python3 honkc/tc/testdata/nominal_defaults/run.py --honkc /path/to/honkc`.

The 28 argument fixtures check ordered defaults after explicit arguments, destination types and literal field inference; captured enclosing arguments retain their lexical identity. The field-context positives use defaulted function generics (§7.1); a complementary required-generic negative retains the explicit-argument rule (§7.7). The 10 payload-free enum fixtures check destination context, ordered defaults, missing required arguments and payload rejection. The component fixture populates the original type's layout and reachability caches before substitution and checks cache invalidation, original preservation and opaque generic identity independently of source-level specialization reuse.

Expected diagnostics and stdout are fixed in each subdirectory's `expectations.json`; a rejection for an unrelated reason is a failure.

Arity negatives also run `parse` to retain the existing division between alias resolution errors and ordinary nominal typecheck errors, while rejecting written attempts to override captured arguments.

Local type scope regressions (internal compiler probes)

Language 3.2: a block-local struct, enum or alias belongs to its block and
has nominal declaration identity; it takes no namespace. Language 11.1:
block declarations are visible throughout their block, except that a
preceding variable delays a declaration of its name until that declaration.
Different scopes can reuse names; two declaration kinds in one scope cannot.

Positive probes cover local declarations shadowing namespace functions in
both parse orders, sibling/nested blocks, forward declarations, variable
scope boundaries, generic aliases, and nested signatures. Negative probes
check sibling nominal distinction, names escaping or being qualified, alias
cycles, and same-scope declaration conflicts. The manifest specifies the
source-contract diagnostics; it is independent of compiler output.

Parser-rejection inputs and inputs preserving one-line source layout use
.honk.in, so the repository formatter can check all ordinary .honk files.
The runner copies this package into its output directory and materializes
those inputs as .honk, preserving relative imports.

Run with an already built compiler:
  python3 honkc/tc/testdata/local_type_scopes/run.py --honkc /path/to/honkc

The follow-up lexical probes check a nearer function hiding an outer enum
(including a captured use), a local type hiding an enclosing type parameter,
and local aliases forwarding implicit type/static-function captures of their
nominal targets. One-line nested/sibling enum uses and generic clones keep
expression bindings distinct even when source coordinates are shared by
copies. The recursive-self-type rejection ensures a local self-name cannot
silently resolve back to the enclosing generic parameter.

# Design

What must be. Each top-level section is one file with its subsections,
unless it is longer than 7 KB; then each subsection is a file, and the
section's own text is a file too or, where it has none, heads its first
subsection's. A file is named by the first section it holds, and a
citation such as "effects §3.2" names a topic and a heading. This file
is an index.

* [1. Overview](01-overview.md)
* [2. Base language](02-base-language.md)
* [3. Effects and lowering](03-effects-and-lowering.md)
* [4. Proofs and the Lean kernel](04-proofs-and-lean-kernel.md)
* [5. Executable model and `lower`](05-targets-and-execfn.md)
* [6. Compilers and stages](06-bootstrap-roadmap.md)

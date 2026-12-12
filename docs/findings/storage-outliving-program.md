# Can storage outlive the program image that made it?

A kernel replaced in place by a new image (a live kernel update) keeps
state the next image must use where it lies, quickly: ideally without work
proportional to its size. Handler storage exists only for its `with`
region (`docs/design/03.7-capability-instances.md`), and state using
pool-relative references reaches a new image only rebuilt from flat
values: `from_bytes` on a type holding one is a compile error
(`docs/design/language/12-builtins-and-stdlib.md`), and foreign calls
cannot take types naming a capability pool (effects §3.7). Flat values can
be used in place when a foreign caller passes them to an `export fn`
(`docs/design/language/07.11-c-exports.md`;
`docs/findings/address-to-reference.md`), and self-relative data comes
back through `from_bytes` only as a copy, after every offset is validated
(`docs/design/language/03.9-relative-references.md`;
`docs/design/language/09.4-type-safe-reuse.md`).

Options:

1. **Trusted view**: a builtin viewing given memory as typed storage
   without validation, an assumption like `extern fn … / {}`, its
   invariant shown by the image that wrote it (a proof both images check).
2. **Validation in place**: a check like `from_bytes`'s that leaves the
   bytes where they lie, run over each part when it is first needed, so
   the cost is spread but not removed.
3. **Persistent storage**: a handler whose storage lives in given memory
   and outlives the program that installed it, its type's layout and
   invariants the contract between images.

Also: if such storage sits at the same virtual address in every image, may
it hold plain references, or only relative ones?

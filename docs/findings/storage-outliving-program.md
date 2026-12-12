# Can storage outlive the program image that made it?

A kernel replaced in place by a new image (a live kernel update) keeps
state the next image must use where it lies, quickly: ideally without work
proportional to its size. Handler storage exists only for its `with`
region (`docs/design/03.7-capability-instances.md`). Flat values can be
used in place when a foreign caller passes them to an `export fn`
(`docs/design/language/07.11-c-exports.md`;
`docs/findings/address-to-reference.md`), but types with internal
references or resizable arrays cannot cross that boundary
(`docs/design/language/07.10-extern-fn.md`). A shard built on pool-relative
references therefore comes back through `from_bytes`, which validates
every relative offset of the whole image
(`docs/design/language/03.9-relative-references.md`, §12;
`docs/design/language/09.4-type-safe-reuse.md`).

Options:

1. **Trusted view**: a builtin viewing given memory as typed storage
   without validation, an assumption like `extern fn … / {}`, its
   invariant shown by the image that wrote it (a proof both images check).
2. **Validation on first use**: `from_bytes` over each part when it is
   first needed, so the cost is spread but not removed.
3. **Persistent storage**: a handler whose storage lives in given memory
   and outlives the program that installed it, its type's layout and
   invariants the contract between images.

Also: if such storage sits at the same virtual address in every image, may
it hold plain references, or only relative ones?

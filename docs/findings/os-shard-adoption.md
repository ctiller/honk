# How does Honk code adopt state another kernel image made, in O(1)?

A VM shard (`os/DESIGN.md` §1) is handler storage that outlives the kernel
image that made it; the next image must use it in place, within a pause of
under 1 ms (§3). Honk has two routes from bytes to typed storage, neither
O(1): `from_bytes` validates every relative offset of the whole image
(`docs/design/language/03.9-relative-references.md`, §12), and handler
storage exists only for the `with` region that holds it
(`docs/design/03.7-capability-instances.md`).

Options:

1. **Trusted view**: a builtin viewing a shard's frames as typed storage
   without validation, an assumption like `extern fn … / {}`, with the
   invariant shown by the kernel that wrote it (a proof both images check).
2. **Lazy validation**: `from_bytes` per shard at its VM's first exit after
   the handover, costing that VM one O(shard) exit that it may notice.
3. **Persistent storage in the language**: a handler whose storage lives in
   given frames and outlives the program that installed it, with its
   type's layout and invariants as the contract between images.

Related: if each VM's shard sits at the same virtual base in every image's
mm, plain references inside it stay valid; may a shard hold plain
references then, or only relative ones?

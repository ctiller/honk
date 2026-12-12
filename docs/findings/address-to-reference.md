# How does Honk code reach memory at a hardware-given address?

A kernel uses memory it did not allocate: device registers (MMIO), page
and IOMMU tables, a loader's memory map, state a previous kernel image
left, and memory a guest or device changes concurrently. Language §3.8
(`docs/design/language/03.8-references.md`) gives references only to
storage Honk created, with no casts (`stdlib/ffi.honk` only copies bytes
out from a foreign address); §13.2
(`docs/design/language/13-c-representation.md`) has no alignment beyond
packing; there is no volatile access; and ordering exists only through
`atomic` globals (§11.1), not for device registers or other memory.

1. Is there a way to view an address range as `T&` or `T[:]`: a trusted
   builtin (an assumption like `extern fn … / {}`), a capability whose
   handler maps memory and returns a slice, or only `extern fn` accessors?
2. Do device-register reads and writes go through capability members (each
   an access never merged or reordered), volatile builtins, or both?
3. Which reads of memory another agent changes concurrently are defined,
   and does `from_bytes`-style validation (language §12) apply to them?
4. Does layout gain an alignment attribute, for hardware tables that must
   sit on 4 KiB boundaries?

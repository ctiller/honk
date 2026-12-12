# How does Honk code reach memory at a hardware-given address?

A kernel uses memory it did not allocate: device registers (MMIO), page
and IOMMU tables, a loader's memory map, state a previous kernel image
left, and memory a guest or device changes concurrently. References have
no casts (`docs/design/language/03.8-references.md`) and `stdlib/ffi.honk`
only copies bytes out from a foreign address, but a foreign caller may pass
an `export fn` a `T&` or `T[:]` parameter
(`docs/design/language/07.10-extern-fn.md`,
`docs/design/language/07.11-c-exports.md`): the boot shim, or an assembly
stub an extern calls that calls an export back, can hand Honk such memory
to use in place. §7.11 speaks only of "Honk storage reachable through
references". §13.2 (`docs/design/language/13-c-representation.md`) has no
alignment beyond packing; there is no volatile access; and ordering exists
only through `atomic` globals (§11.1), not for device registers or other
memory.

1. May a foreign caller pass an export storage Honk did not create, such
   as MMIO, a page table or a previous image's memory, and what must hold
   of it?
2. Is there also a way inside Honk to view an address range as `T&` or
   `T[:]`: a trusted builtin (an assumption like `extern fn … / {}`), a
   capability whose handler maps memory and returns a slice, or only the
   export route?
3. Do device-register reads and writes go through capability members (each
   an access never merged or reordered), volatile builtins, or both?
4. Which reads of memory another agent changes concurrently are defined,
   and does `from_bytes`-style validation (language §12) apply to them?
5. Does layout gain an alignment attribute, for hardware tables that must
   sit on 4 KiB boundaries?

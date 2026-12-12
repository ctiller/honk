# How does Honk code reach memory at a hardware-given address?

A kernel reads and writes memory it did not allocate: device registers
(MMIO), page tables and IOMMU tables at physical addresses, the loader's
memory map, the handover image (`os/DESIGN.md` §3), and guest memory when
emulating an instruction. Language §3.8 and §13.2
(`docs/design/language/13-c-representation.md`) give references only to
storage Honk created; there is no address-to-reference conversion, and no
volatile access, ordering or fence for device registers.

Questions:

1. Is there a way to view an address range as `T&` or `T[:]` (a trusted
   builtin, like `extern fn ... / {}`; a capability whose handler maps
   frames and returns a slice; or only `extern fn` accessors)?
2. Device registers: do MMIO reads and writes go through capability members
   (so each is an access the compiler never merges or reorders), through
   volatile builtins, or both?
3. Guest memory changes under the kernel while the guest runs on another
   CPU. Which reads of it are defined, and does `from_bytes`-style
   validation (language §12) apply to it?
4. Page-aligned storage: hardware tables need 4 KiB alignment. Does layout
   (§13.2, packed, no alignment) gain an alignment attribute, or does the
   kernel place such tables only in frames it maps itself (question 1)?

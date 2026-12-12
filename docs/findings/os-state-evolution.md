# How does a kernel read state an older kernel wrote?

The handover (`os/DESIGN.md` §3) passes the kernel's state pools as
`to_bytes` images (`docs/design/language/12-builtins-and-stdlib.md`), which
`from_bytes` checks against the reader's type. A new kernel whose `Vm` or
`Vcpu` record differs cannot read them as its own type.

Options:

* **Frozen schema**: the handover format is its own versioned module whose
  types change only by a new version; each kernel reads its own and the
  previous version.
* **Migration chain**: each kernel version carries the previous version's
  types and a function from them to its own; older images go through the
  chain.
* **Self-describing images**: the image carries a type description and the
  reader maps fields by name, with defaults for new fields.

Also: is a handover to an *older* kernel (rollback) required, and does the
reader's invariant check (`os/DESIGN.md` §1) reject an image or repair it?

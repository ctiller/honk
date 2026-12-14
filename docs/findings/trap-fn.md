# `trap fn`: a hardware entry, as built

Craig asked for one entry kind covering exits, interrupts and exceptions
(`docs/findings/hardware-entry-stand-in.md`). This is the design honkc
now accepts under `--freestanding`, for audit. It proposes a §7.13 beside
`docs/design/language/07.11-c-exports.md`.

    trap "hv_exit" fn on_exit(info_pa: u64) -> u64 / { phys::PhysMem } { ... }

* Its C symbol is the string (default: its name), with export's
  convention. Foreign code, a trampoline the hardware event runs, calls
  it. Honk code may not call it, and it is not written `export`. It is in
  the `--header` header.
* Row and defaults are as for an export: `Abort`, `Check`, and the
  defaults of capabilities named in its row (effects §3.6).
* It runs on a data-stack block of its own. Its handlers sit above any
  stopped code's, and it cannot reach those (Q2 of
  `docs/findings/hardware-entry-points.md`): state comes only through its
  arguments and capabilities.
* It may run while another entry is stopped inside an extern call, as an
  interrupt in an exit's HLT wait does in `os/hv/main.honk`: in a program
  with an entry, every extern call writes back the stack tops it holds,
  so the entry starts above the stopped code's data. Stopped anywhere
  else (a fault, an interrupt while Honk code runs), it may be part way
  through the runtime (heap, caught failure) or hold newer data than the
  tops show. So such an entry must not return to it, and stops the
  machine if it does (a flag calls to foreign code set).
* Q3, borrows across interrupts: masking stays a convention of the
  trampolines, outside the checker. The slice's Honk runs with interrupts
  masked, and only externs unmask them.

Accept this shape? Should interrupt masking become a capability?

# `std.phys`: `PhysMem` maps physical memory, as built

Craig answered `docs/findings/hardware-memory-stand-in.md` with a
capability (Q2 of `docs/findings/address-to-reference.md`). This is what
`stdlib/std/phys.honk` now holds, for audit.

    capability PhysMem {
        fn map(pa: u64, n: i64) -> u8[:] { phys_bytes(pa, n) }
        fn addr(s: const u8[:]) -> u64 { phys_addr(s) }
    }

* The defaults use two builtins, which only the standard library may call
  and only `--freestanding` builds. They treat physical memory as
  identity-mapped: the slice's firmware tables are. A program may handle
  `PhysMem` itself, say over a buffer in a test
  (`os/hv/tools/fstest/fstest.honk`).
* The slice has storage that outlives the program, like `embed_file`'s,
  but writable. What it returns is trusted, as an `extern fn ... / {}`
  is: the range is memory or device registers, and nothing else writes it
  while it is in use. Two slices in use at once do not overlap unless
  both are read only. Nothing checks these.
* Only `u8[:]`: a typed view would need layout and alignment answers (Q5).
  Q3 and Q4 (volatile access, concurrent writers) stay open.

Is a byte slice with these trust conditions the right first form, and
should `map` take a typed form later?

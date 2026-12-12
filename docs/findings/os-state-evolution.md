# How does a kernel read shards an older kernel wrote?

`os/DESIGN.md` §3 keeps every shard in place in handover form and forbids
work proportional to shards in the pause, so a new kernel cannot convert
all shards before resuming VMs. A new `Vm` or `Vcpu` layout therefore needs
one of:

* **Frozen in-place format**: shard layouts change only by a new format
  version, and each kernel reads its own and the previous version in place
  for as long as a shard keeps the old one.
* **Lazy migration**: the new kernel converts a VM's shard at that VM's
  first exit after the handover (that one exit takes O(shard) time), or in
  the background with the VM running on the old layout until it is done.
* **Spare fields only**: layouts reserve room, and new kernels may give
  meaning to reserved fields but never move existing ones.

Also: must a handover to an *older* kernel (rollback) work, and does the
check a kernel makes of an adopted shard (`os-shard-adoption`) reject a
shard that breaks the isolation invariant, or repair it?
`docs/design/language/09.4-type-safe-reuse.md` governs what `from_bytes`
accepts today.

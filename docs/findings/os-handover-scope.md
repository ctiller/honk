# What else must a kernel handover preserve?

`os/DESIGN.md` §3 holds the handover to O(1) and under 1 ms, keeps hardware
tables and devices running through it, and adopts shards in place. Open:

1. **Guest time**: does guest-visible time (TSC, timer deadlines) run
   through the pause, so a timer due in it fires up to 1 ms late, or is the
   guest's clock held back by the pause?
2. **New kernel source**: where does the next image come from (a management
   VM, a disk, the network, or the running image itself for recovery), and
   what checks it before the pause (a signature, or a proof artifact per
   `docs/design/04.3-proof-artifact.md`)?
3. **Fallback**: if the new kernel cannot adopt the global shard, does it
   return to the old image, kept mapped until the new one commits?
4. **A rejected VM shard**: when the new kernel's check of one VM's shard
   fails, is that VM stopped, left to the old kernel's code (both images
   resident), or does the whole handover roll back?

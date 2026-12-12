# What must a kernel handover preserve, and how strictly?

`os/DESIGN.md` §3 aims at the stated ideal of an O(1) handover under 1 ms
that VMs do not notice: it keeps hardware tables and devices running
through it and adopts shards in place. Open:

1. **The ideal's force**: is it a bound every design choice must meet, or
   a target? May a VM take one slower exit after a handover (lazy
   adoption or migration, `os-shard-adoption`, `os-state-evolution`)?
2. **Guest time**: does guest-visible time (TSC, timer deadlines) run
   through the pause, so a timer due in it fires up to 1 ms late, or is the
   guest's clock held back by the pause?
3. **New kernel source**: where does the next image come from (a management
   VM, a disk, the network, or the running image itself for recovery), and
   what checks it before the pause (a signature, or a proof artifact per
   `docs/design/04.3-proof-artifact.md`)?
4. **Fallback**: if the new kernel cannot adopt the global shard, does it
   return to the old image, kept mapped until the new one commits?
5. **A rejected VM shard**: when the new kernel's check of one VM's shard
   fails, is that VM stopped, left to the old kernel's code (both images
   resident), or does the whole handover roll back?

# What does an unhandled Abort in the kernel do?

`docs/design/03.6-entry-points.md` installs the `Check` and `Abort`
defaults at every entry point; on a host an unhandled `Abort` prints and
ends the process. A kernel has no process to end, and a failed check while
handling one VM's exit need not take down the others.

Options:

* **Halt** every CPU after reporting on the console.
* **Fail the VM**: the entry that handled a VM's exit catches the abort,
  stops that VM, and keeps the rest (needs state left consistent, e.g. by
  committing changes only at the end of an exit).
* **Recover by handover**: report, then hand over (`os/DESIGN.md` §3) into
  a fresh copy of the kernel image, which adopts the last consistent state.

Which, and does `Check::stack` follow the same rule?

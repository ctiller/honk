# A runtime unwind skips intermediate `defer` blocks

`docs/design/language/09.3-runtime-checks.md` requires a handler's unwind to
run the `defer` blocks of the frames it leaves and restore data-stack
watermarks. The compiled runtimes unwind a failed check by `longjmp` to the
catch region (`gs_fail` -> `gs_catch_throw`, `crates/honk0/src/runtime/`;
be/lower `extn.honk`), which restores the region's watermarks but runs no
`defer` of the frames between the check and the region. No acceptance case
has a `defer` between a failing check and its handler's region.

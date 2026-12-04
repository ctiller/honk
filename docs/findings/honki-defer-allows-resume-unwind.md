# honki accepts `resume` and `unwind` inside `defer` blocks

`docs/design/03-effects-and-lowering.md` and `docs/design/language/06.6-defer.md` forbid control transfers (`return`, `resume`, `unwind`, `become`) that escape a `defer` body.

In `honki/check/stmt.honk`, `Return` checks `g.in_defer > 0` at line 288 and reports `"return cannot leave a defer body (§6.6)"`. However, the `Resume` (lines 469-475) and `Unwind` (lines 476-485) arms check `g.ctl_resume` / `g.ctl_with` / `g.ctl_region` without checking `g.in_defer > 0`, so honki accepts `resume` and `unwind` nested inside `defer` blocks inside effect handlers.

Fix: reject `Resume` and `Unwind` when `g.in_defer > 0` in `honki/check/stmt.honk` alongside `Return` and `Become`.

# How precisely definite assignment finds where an unwinding region may end

`docs/design/language/04.4-assignability.md` rejects "paths that could
assign" an uninitialized `let` twice, but does not say how precisely a
checker decides that a region whose handler unwinds (effects §3.1) may
end at a point. `honki/check/dpoints.honk` is coarser than the program
can be shown to run, in two ways:

* every call of a top-level function is a point (`PT_ANY`), even one that
  can perform nothing: with `fn nop() { }`, `with Check { ...unwind... }
  { y = 1; nop(); return; } y = 2;` is rejected;
* a perform is judged by the handler's capability, not the member it
  reaches: under `with Two { effect a() { resume } effect b() { unwind } }`,
  `y = 1; Two::a(); return;` then `y = 2` is rejected, as is a call of a
  `fn` member of such a handler.

Neither can run `y = 2` after `y = 1`. Both rejections hold on main's
honki too.

Candidates: state in §4.4 that a call or perform under such a handler may
end its region whatever the callee or member does (honki as it is); or
that only a callee or member that may itself unwind does, and make
`dpoints.honk` follow, with a case for each.

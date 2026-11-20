# A nested body's store of a `let` bound by `&`: verdicts no case pins

`honki/check/bodylet.honk` (with `call_arg_stores`,
`honki/check/nestcall.honk`) follows a one-name `let` of a nested body
that a store into a captured holder gives whole, back to a `&` of a place
rooted at a parameter. In `tests/errors_tc/shrink_merged_readback_global.honk`'s
`main` (`NODES[1].next .= &OTHER;` or not), honki now rejects
`NODES.clear()` while `G` is used ("cannot clear NODES while G is still
used") with `put` written as each of these, which honki at `8509f36cf`
accepts and language §5.1 rule 4
(`docs/design/language/05.1-grow-only-arrays.md`), §7.5 and §9.2 reject:

* `let h = &ns[1]; G = Box { n: h };`, called once, in a `while` loop,
  or after `if c { put(OS, false); }` in its body;
* `let h = &ns[1]; let r: N& = if c { h } else { OTHER }; G = Box { n: r };`
  with `c` true or false;
* `match` arms where only an arm binding no `h` stores `Box { n: h }`;
* the first form with `G = Box { n: OTHER };` after the call (§5.1
  "Emptied holders": only a reference-free value empties `G`; honki at
  `8509f36cf` rejects the same with `G = Box { n: ns[1] };` in `put`).

It still accepts the forms where the stored name is a `for` variable, an
arm's binder, a later `let` of the name, or `put(OS, ...)`. One of these
needs a reject case under `tests/errors_tc/` beside the listed one. Such
a program with a second error now reports the clear first when that error
is in `put`'s body or a function declared after `main` (one in `main`'s
own statements, or a function before it, still comes first), the order
honki already gives the clear with `G = Box { n: ns[1] };` in `put`.

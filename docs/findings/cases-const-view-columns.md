# Two const-view rejection cases name a column off their error

* `tests/errors_tc/slice_ref_load_const_ref.honk` expects 13:43, the `=` of
  `q = p;`. It copies `tests/errors_tc/slice_ref_load_const_slice.honk`,
  whose `p` is at column 43, but its parameter `const (u8[:])&` is two
  characters longer, so its `p` is at column 45. `honki` reports the
  read-only slice at 13:45, as the sibling case does at its `p`.
* `tests/errors_tc/variable_literal_slice_argument.honk` expects 14:55, a
  space after `t.n = 9;`; the write it describes, `t.n`, is at column 47
  (`honk0` reports 14:47).

Fix: `column: 45` and `column: 47`.

The second case also relies on reading
`docs/design/language/04.2-construction-contexts.md`'s "argument to a
`const` slice parameter" as covering a parameter written `Txt[:]` whose
read-only specialization (§9.5) then fails at the write; `honki` rejects
the literal at the call instead. If the call is the intended error, the
oracle's line and column should name it.

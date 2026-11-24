# Remaining non-closed element-copy holder forms without acceptance cases

`honki/check/elemcopy.honk` (`holder_closed`) falls back to holder-rooted
judgement (§9.2, `docs/design/language/09.2-roots-and-depth-check.md`) when
a local holder has other uses before an element-copy call. The loop-after-copy,
push, generic-callee, and method-callee forms are covered under
`tests/errors_tc/element_copy_*_reject.honk`, while these additional
non-closed holder forms still lack rejection cases:

* element or field write on the holder before the copy;
* taking a view, reference, or `move_from` of the holder;
* a struct holding the holder;
* use of the holder inside a nested block or nested function;
* a call whose parameter writes, passes on, or returns the holder.

Each form needs a rejection case copying a view of an inner `buf` into an
outer `kept` so it exercises `holder_closed`'s fallback while remaining a
genuine §9.2 rejection.

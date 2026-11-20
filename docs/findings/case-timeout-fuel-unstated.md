# What a case's `timeout` means for `honki`'s fuel is unstated

`docs/rules/testing.md` lists `timeout` (`"short"`, `"moderate"`,
`"long"`, `"eternal"`) among the frontmatter keys and says nothing more;
`docs/design/05-reference-semantics.md` §5.1 gives `honki` fuel "so every
run ends" but no amount. `honki/driver/suite.honk` (`fuel_of`) picks one:
20,000,000 for `"short"` (and an absent key), scaled 6, 24 and 720 times
"as the compilers scale its time".

Three findings say a listed case's run needs more fuel than "short"
gives once its `honki` check passes on a branch build:
`docs/findings/honki-builtin-function-value.md`
(`tests/runtime/trim_memory_paths.honk`, out at 120,000,000),
`docs/findings/honki-dictionary-get-key-root.md`
(`tests/stdlib/stdlib_dictionary_model.honk`, out at 100,000,000) and
`docs/findings/honki-growshrink-element-copy.md`
(`tests/stdlib/stdlib_sort.honk`, out at 100,000,000). None of the
three declares a `timeout`; each is listed in `tests/baseline/honki.txt`.
The first two findings call their case defective for lacking
`timeout: "long"`. Whether any is defective depends on a calibration no
text states: the cases may fit "short" for the compilers, and `honki`'s
amount is its own.

Options, not picked:

* `testing.md` states each `timeout`'s budget for `honki` (fuel, or a
  rule deriving it), and the cases declare what that needs (case
  defects);
* `testing.md` says a case's `timeout` bounds compiled runs only, and
  `honki`'s fuel per class is `honki`'s to size so every case declared
  "short" fits (then all three are `honki` gaps: fuel, or interpreting
  bulk array operations without per-byte steps).

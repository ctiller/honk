# What a case's `timeout` means for `honki`'s fuel is unstated

`docs/rules/testing.md` lists `timeout` (`"short"`, `"moderate"`,
`"long"`, `"eternal"`) among the frontmatter keys and says nothing more;
`docs/design/05-reference-semantics.md` §5.1 gives `honki` fuel "so every
run ends" but no amount. `honki/driver/suite.honk` (`fuel_of`) picks one:
20,000,000 for `"short"` (and an absent key), scaled 6, 24 and 720 times
"as the compilers scale its time".

Two findings call a case defective for lacking `timeout: "long"`:
`docs/findings/honki-builtin-function-value.md`
(`tests/runtime/trim_memory_paths.honk`, out of fuel at 120,000,000 on a
branch build, its 2 MB arrays walked byte by byte) and
`docs/findings/honki-dictionary-get-key-root.md`
(`tests/stdlib/stdlib_dictionary_model.honk`, out at 100,000,000). Neither
case declares a `timeout`; each is listed in `tests/baseline/honki.txt`.
Whether they are defective depends on a calibration no text states: the
cases may fit "short" for the compilers, and `honki`'s amount is its own.

Options, not picked:

* `testing.md` states each `timeout`'s budget for `honki` (fuel, or a
  rule deriving it), and the cases declare what that needs (the two
  findings stand as case defects);
* `testing.md` says a case's `timeout` bounds compiled runs only, and
  `honki`'s fuel per class is `honki`'s to size so every case declared
  "short" fits (then both are `honki` gaps: fuel, or interpreting bulk
  array operations without per-byte steps).

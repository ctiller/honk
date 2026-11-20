# Appended declarations change errors in incomplete source

`honki/tools/metamorphic.py` claims its append, cycle, and shadow rewrites
preserve the first diagnostic. They append declarations after any source
ending in a newline, including an incomplete declaration.

With `fn incomplete(` followed by a newline, the reference checker reports
`2:1: error: expected ')' in function declaration, found 'end of file'`.
All three rewrites instead report
`3:1: error: expected identifier in parameter list, found 'fn'`.
The harness reports three unlisted differences even though the checker
correctly rejects both inputs. This also follows from the unchanged
rewriters on main; native-path normalization only makes the diagnostics
comparable.

Under `docs/design/07.2-diagnostics.md`, the first error belongs to the
actual source; appending text inside an unfinished declaration need not
preserve it. Skip these rewrites when the appended text would still be
inside an unfinished construct, or define a comparison suitable for
parse-rejected sources.

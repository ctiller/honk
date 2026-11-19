# Listed cases outside honki that `honki-cases-outside-honki` does not name

`tests/syntax/namespaces.honk`, listed in `tests/baseline/honki.txt`,
calls `thread_spawn(image::worker, 41)` (language §11.2); `honki run` ends
it "not defined by honki yet", and with its three thread lines removed it
runs to the end. `tests/stdlib/stdlib_json.honk`, also listed, declares
its own `extern fn ldexp` and is rejected first in `stdlib/json/tree.honk`,
as `tests/threads/thread_static_views.honk` is.
`docs/findings/honki-cases-outside-honki.md` enumerates the listed cases
`docs/design/05-reference-semantics.md` §5.1 puts outside honki without
either.

Fix: name both in that finding's list.

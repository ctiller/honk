# Does a run show where one write to standard output ends and the next begins?

What the spec says:

* `docs/design/05-reference-semantics.md` §5.1: "The outcome carries the run's **output trace**: what it wrote to standard output, standard error, and files, in order."
* `docs/design/03.5-platform-effects.md` §3.5: "The `os` function `print(text)` calls `Stdio::write_out` once with `text` and a trailing newline."
* `docs/design/language/03.7-strings.md` §3.7: "`print(f"…")` writes it in a single write, preventing line interleaving across threads (§11.2)."

The order of text, within a stream and across the two, is in the output trace. Nothing says whether the trace has the writes or only the text: whether a run that writes `ab` and then `c` has the trace of one that writes `a` and then `bc`, or `abc` at once, or that also writes an empty text. §3.5 and §3.7 fix how often `print` writes, and give the reason (interleaving), but do not say that compiled code may not join or cut `Stdio` writes of one thread.

What the implementations do: `honki` tells its `Host` of each write apart, the empty ones too. honkc's IR and x86-64 runs make the same calls in every program tried.

What was done until this is answered: the observed proofs of `verify/demand/correspond.honk` compare each stream's text and its order across the streams and the run's other sync points, and leave the boundaries and empty writes out (`asks_owe`). The full proofs compare each write.

Question: may compiled code join two adjacent writes to one stream, cut one in two, or drop a write of no text?

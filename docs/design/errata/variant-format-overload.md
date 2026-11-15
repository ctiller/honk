# A format overload declared for a variant type is still used

Language §3.7 gives a variant type no format hook of its own, but `honki`,
`honk0` and `honkc` all use `fn format(out: append u8[>..]&, h: Tone.Hi)`
for `{h}`, printing `hi` instead of `Hi { 2 }`. Fix: say whether declaring
one is an error, make the implementations follow it, and add a case.

# The compilers render a variant value without its enum's hook

Language §3.7 renders a value of a variant type through its enum's hook;
with only `fn format(out, t: Tone)` declared, `honk0` and `honkc` render a
`Tone.Hi` value structurally (`Hi { 2 }`) where `honki` prints the enum
hook's text. Fix: render it through the enum's hook.

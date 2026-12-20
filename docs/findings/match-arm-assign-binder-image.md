# What a match arm's in-place binder names after the matched variable is assigned

This asks only what follows if `docs/findings/honki-match-arm-whole-assign.md` is answered "accepted"; if that program is an error, nothing is left to ask.

What the spec says: `docs/design/language/08-adts-in-use.md` §8.1 has a binder of a non-fixed payload name the matched variable's storage. It does not say what the binder names once the variable holds another variant.

What honki does, on that finding's program: the read of `p.x` after the assignment gives the old payload's `x`, while its memory image at the `print` (`verify/demand/correspond.honk`) shows `p` as a reference into `e`, whose storage now holds `E.C`. So the image has `p` reaching a value that `p` does not read.

Question: after the assignment, does `p` name the old payload or the storage `e` now has?

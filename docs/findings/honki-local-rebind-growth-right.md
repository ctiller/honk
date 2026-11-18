# Reference checker does not narrow an unqualified local's growth right on `.=`

`docs/design/language/09.7-inferred-and-declared-rights.md` §9.7 specifies that
a local reference variable written without an explicit right takes the meet of
its growth capability (`write` vs `append` when writable, or `read` vs
`const append` when `const`) across its initializer and all `.=` rebindings to
it.

`honki/check/lend.honk` (`rebind_right`) and `honki/check/rebind.honk`
(`check_rebind`) set an unqualified local's right from its initializer alone and
do not narrow its growth capability when `.=` rebinds it to a reference without
`append`.

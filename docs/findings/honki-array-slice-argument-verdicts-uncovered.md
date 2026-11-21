# A callee's store of an array parameter's element copy keeps its root

`docs/design/language/03.10-slices.md` converts an array argument to a
whole-array slice.
`tests/lifetimes/array_slice_argument_static_fields_ok.honk` copies a
holder of a static string out of an array parameter (`kept.push(s[0])`)
and uses it after the source array's block ends; its static view
outlives that array (§9.2 value copying). The reference checker rejects
it as storing a reference rooted at its array parameter, including with
an explicit slice argument.

Let `honki/check/storesum.honk` summaries tell a whole element copied by
value from a view of the parameter's storage, and judge the copy by what
the argument's elements hold, keeping
`tests/errors_tc/array_slice_fixed_store_outlives_reject.honk` rejected.

Judging the copy by the argument local's recorded roots is unsound: in
`{ var buf: u8[>..] = "abc"; var frags: Fragment[>..] = []; fill(frags, buf); keep(frags, kept); }`,
with `fn fill(fs: Fragment[>..]&, t: const u8[:]) { fs.push(Fragment { text: t }); }`,
frags's records do not hold buf, yet the copy kept outlives it; this
program must stay rejected (it is today, naming frags).

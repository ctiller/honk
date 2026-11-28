# A function value's failed check goes to the receiver's `with Check`

`docs/design/03.4-handler-scope.md` says a capability used by a function value
or block literal "is handled where the value is passed ... handlers the
receiving function installs do not handle it", except capabilities the
receiving parameter's constraint names. `Check` and `Abort` are capabilities
(`docs/design/03-effects-and-lowering.md` §3.1, "the implicit `Check` and
`Abort` capabilities"), and 03.4 makes no exception for them.

```
fn recv<{F}>() -> i64 { return with Check { effect index(i: i64, len: i64) { unwind 2 } /* others unwind -2 */ } { F(); 0 }; }
// main: with Check { effect index(...) { unwind 1 } /* ... */ } { recv() { get(args.len + 4); } }
// where get(k) indexes a one-element array
```

By 03.4 the block's failed index check reaches main's handler: `1`. honki,
honkc C and honkc x64 all print `2`, the receiver's: honki's Check entry for
the receiver sits above the passer's, and honkc's catch frames are dynamic.
No acceptance case covers a check failing in a block passed into a
`with Check`.

If Check and Abort are meant to be exempt from 03.4's rule, the text needs to
say so; otherwise honki and honkc need to change.

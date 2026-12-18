# Is `copy` of a slice, or of a reference to one, an error?

```honk
let a: i64[2] = [1, 2];
let s = a[..];
let t = copy(s);         // a slice
let u = copy(&s);        // a reference to a slice
```

* `docs/design/language/04.1-values-and-passing.md` §4.1: "Copying a
  reference or slice copies the reference or slice itself, never the
  pointee."
* `docs/design/language/04.2-construction-contexts.md` §4.2: "`copy(x)`:
  constructs a fresh copy of stored value `x` (or reference pointee) at the
  destination (§4.1)."
* `docs/design/language/12-builtins-and-stdlib.md` §12: `copy(x: T) -> T`,
  "Produces an independent value copy of `x` (§4.1)."

Read together these make `copy(s)` the slice `s` itself and `copy(&s)` the
slice it names; no sentence makes either an error.
`tests/errors_tc/copy_slice_reference.honk` expects `copy(&s)` rejected with
"copy takes a value or a reference, not a slice" ("A reference to a slice
cannot bypass the restriction on copying slices"), citing §3.10, §5.3 and
§4.1, none of which states that restriction.

What the compilers do:

* honkc rejects both `copy(s)` and `copy(&s)`: "copy takes a value or a
  reference, not a slice".
* honki rejects `copy(&s)` with the same message (since 13549fbf7) and
  accepts `copy(s)`, which gives the slice: with `s` writable, writing
  `t[0] = 9` changes `a`.

Question: is `copy` of a slice, or of a reference to one, an error? If it is,
the restriction needs a sentence (and honki's acceptance of `copy(s)` goes);
if not, the test and both compilers' rejections go.

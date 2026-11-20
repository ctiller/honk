# honki's class store and holder rules miss some argument forms

§9.2 (`docs/design/language/09.2-roots-and-depth-check.md`) roots a
parameter at each call site's argument. honki accepts, on main and since
`honki/check/clsstore.honk`, these programs whose runs end stuck:
1. a value made from `p` and passed with `p` to a callee that pushes it
   into `p`'s field: `fn put(c: Context&, v) { c.inputs.push(v); }`
   called as `put(c, c.storage[0..2])` (near
   `docs/findings/honki-class-store-forwarded-fields.md`);
2. the class store when the argument is an array element (`process(h[0])`)
   or the parameter is a by-value `Context`.
`honki/check/holdlocal.honk` misses `loc.append([p.r])` and a read through
`var loc2 = loc[..]`; and `honki/check/indexing.honk` accepts `index_of`
through a by-value holder inside a nested function
(`fn f2() { find(h, spare) }`), whose run ends stuck. Each needs a reject
case before honki changes.

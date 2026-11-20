# honki does not judge a store into a struct parameter's field that may be another parameter's storage

Language §9.2 Store (`docs/design/language/09.2-roots-and-depth-check.md`):
a store reached through an inexact reference must outlive every candidate
owner "capable of holding that pointee type (§9.5), including caller
storage behind a parameter". `tests/errors_tc/store_reached_table.honk`'s
`process(c: Context&, table: (const u8[:])[>..]&)` pushes `name`, rooted
at `c`, into `c.inputs`, which may point into `table`; the case expects
24:19 "storing a reference rooted at c, which does not outlive the
destination: it is reached through a reference that may point into
table". `honki check` accepts it.

The judgment must be made per call site: parameters inherit roots from
each call site (§9.2) and keep caller precision (§9.5 rule 3). Rejecting
in the body whenever another writable reference parameter can hold the
array was declined: it rejects these valid programs, which `honki run`
accepts today (printing `argument` and `1`), and which each need an ok
case before a fix lands:

* the same `process`, with `text`, `storage`, `inputs` and `c` declared
  in main's outer block and `table = [text[..]]` in an inner block,
  `process(c, table)` there;
* `process(c: Context&, table: (const u8[:])[>..]&, names: const
  (const u8[:])[:]) { c.inputs.push(names[0]); table.push("t"); }`,
  with `text`, `names`, `inputs` and `c` in main's outer block and
  `table` in an inner block.

Fix: record such a store in the callee's summary, and at each call judge
the stored value's root against every argument storage the field may
name, as `honki/check/clsstore.honk` judges a store between one
parameter's storages.

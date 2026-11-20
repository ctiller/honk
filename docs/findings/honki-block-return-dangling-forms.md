# honki accepts three dangling returns out of blocks

Each is accepted by `honki check` and its run ends "honki: stuck"
(language §9.2 Return, `docs/design/language/09.2-roots-and-depth-check.md`;
§7.9, `docs/design/language/07.9-return-from.md`):

* `apply(1) { i => return loc[i]; };`, where `loc` is a local of the
  function the block returns from;
* `apply() { x: i64& => each(1) { i => return x; }; }`, where `apply`
  passes `&local` (a nested block returning the outer block's parameter);
* `return if c { x } else { G };`, where `x` is rooted at the home
  function's local.

`honki/check/extent.honk` and `honki/check/funval.honk` root none of these
returns. Fix: root a block's return through indexing, nested blocks and
conditionals as for a direct return; add a reject case for each.

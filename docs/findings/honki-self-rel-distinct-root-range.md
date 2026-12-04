# honki skips self-relative offset range checks across distinct roots

`docs/design/language/03.9-relative-references.md` requires writes and conversions producing a fixed-width self-relative reference (`T@w`, e.g., `@8` or `@16`) to check that the target is within range of the holder storage root; targets outside the holder's storage root are invalid or checked via `Check::convert`.

In `honki/run/layout.honk`, `rel_check` (lines 340-346) checks `u.d == 0` (self-relative references) with:

```honk
let fb, fs, fo = root_byte(g, st, hs, ho, 0);
if fb < 0 || fs != ts || fo != to { return normal(); }
```

When holder `(hs, ho)` and target `(c.s, c.o)` resolve to different roots (`fs != ts || fo != to`), `rel_check` immediately returns `normal()` without checking offset representability or failing `Check::convert`.

Fix: enforce `rel_check` root-identity / representability rules consistently rather than silently returning `normal()` when `fs != ts || fo != to`.

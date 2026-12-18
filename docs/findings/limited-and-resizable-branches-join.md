# Branches of `T[..k]` and `T[>..]` with no destination type

```honk
var g: i64[>..] = [1, 2];
var m: i64[..4] = [3];
var b = if c { m } else { copy(g) };        // or block { if c { break m; } break copy(g); }
b.push(5); b.push(6); b.push(7); b.push(8);
```

`docs/design/language/06.4-control-expressions.md` §6.4 rule 5 unifies
array branches along "`T[k]` / `T[]` < `T[>..]` < `T[>..<]`", "the minimum
array or slice shape demanded by the branches and usage"; `T[..k]` is not in
that order. Rule 7 joins them as a slice only when "a branch is a slice or
usage requires one", and a `push` needs an owned array. No text says whether
these branches unify, or at which shape.

* honkc rejects both forms: "branches have mismatched types: i64[..4] vs
  i64[>..]".
* honki accepts both and takes an order-dependent type: the `if` above gives
  `b` the type `i64[>..]` (prints `[1, 2, 5, 6, 7, 8] 6`), and with the
  branches swapped `i64[..4]` (capacity exceeded at the fourth push); the
  `block` takes its first `break`'s type, so the order is the other way round
  there.

Question: do a `T[..k]` branch and a `T[>..]` branch unify where no
destination type is given and, if so, at which shape (`T[>..]`, as rule 5's
"grown" suggests for owned arrays, or `T[..k]`)? If not, it is the type error
honkc gives. In either case, honki's dependence on branch order goes.

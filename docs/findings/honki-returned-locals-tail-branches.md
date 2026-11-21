# The reference checker misses different locals a tail `if` returns

`docs/design/language/07.3-returns-and-placement.md`: different locals
returned across distinct branches have no guaranteed placement; each
return is checked as a copy (§3.9) made before deferred actions (§6.6).
`honki/check/nrvo.honk` (`returned_locals`) counts the body's tail only
when it names a local, so a tail `if` choosing a local is missed:

```honk
fn pick(first: bool) -> i64[>..] {
    var a: i64[>..] = [1];
    var b: i64[>..] = [2];
    defer a[0] = 99;
    if first { a } else { b }
}
```

`print(f"{pick(true)[0]} {pick(false)[0]}")` prints `99 2`; the copy rule
gives `1 2`. With `Cell[>..]` locals (`struct Cell { id: i64, neighbors:
(Cell&<u32>)[..4] }`) and no defer it is accepted, where §3.9 forbids the
copy. Each needs an acceptance case. Candidate fix: count the locals a
tail yields through its `if` branches and blocks as returns.

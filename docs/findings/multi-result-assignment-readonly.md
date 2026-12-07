# Multiple assignment loses returned slice constness

`honki/check/tuples.honk::check_assign_tuple` does not reject an
unqualified slice result specialized to a read-only argument when storing
it into a writable slot. This violates the slots rule in
`docs/design/language/09.5-writability.md`:

```honk
fn halves(s: u8[:]) -> u8[:], u8[:] { return s[..1], s[1..]; }
program main() / {} {
    let s: const u8[2] = [3, 4];
    var w: u8[2] = [5, 6];
    var a, b = w[..1], w[1..];
    a, b = halves(s[..]);
    a[0] = 9;
    assert s[0] == 9 by runtime_check();
}
```

The reference interpreter accepts and runs this with exit 0, mutating
constant storage. Binding through `let a, b = halves(s[..])` instead
preserves read-only access. Expression evidence on the assignment call
does not repair the loss.

Assignment must derive each result's constness from the returned
expression. Marking every slice result read-only when any argument is
read-only also rejects valid calls returning an unrelated writable
argument; the plain and evidence cases in
`tests/proofs/runtime_check_multi_result_unrelated_plain_ok.honk` and
`tests/proofs/runtime_check_multi_result_unrelated_evidence_ok.honk`
cover that neighbor.

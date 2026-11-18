# Which overwriting values are reference-free is undefined

Language §5.1 (`docs/design/language/05.1-grow-only-arrays.md`, emptied
holders) empties a holder overwritten with "a reference-free value"
and gives only literal examples (`[]`, `""`, `.= null`). It does not say
whether a value naming a local that views static data or other storage
is one. Below, `words = ["", other]` with `let other = "o";` holds no
view of `out`: honk0 and honkc accept the program, and honki accepted it
before `honki/check/heldfield.honk` (`ref_free`) took only literals; it
now rejects it (`cannot clear out while words is in scope`):

```honk
fn emit(out: excl u8[>..]&) {
    var words: (const u8[:])[>..] = ["x", "y"];
    let other = "o";
    for i in 0..2 {
        words = ["", other];
        out.clear();
        out.append("ZZZZZZZZ");
        print(f"{words[0]}");
        words[0] = out[..];
    }
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var buf: u8[>..] = [];
    buf.append("abc");
    emit(excl buf);
}
import os;
```

Options: (a) reference-free means a literal, `null` or `[]`, built only
of such (reject); (b) any value whose recorded roots exclude the shrunk
array (accept). Then add the case under `tests/`.

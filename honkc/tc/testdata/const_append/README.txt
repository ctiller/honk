Const-append compiler regressions

Run using an already built compiler:
  python3 honkc/tc/testdata/const_append/run.py --honkc /path/to/honkc --out /tmp/const-append-results

The execution fixture covers push, append, resize with fill, inferred callee
rights, a declared reference field, format hooks, member formatting, byte
output, and balanced grow-shrink restoration. A plain const format overload
must fall back to structural formatting. Negative fixtures check element and
push-result writability, const value paths, writable reference slots, the
first-reference qualification of compound rights, limited arrays, and outputs
that grant read alone. Rejections must match the relevant type diagnostic.

The output buffer has four bytes: P, !, then the ULEB128 payload length 1
and payload byte 7 from to_bytes([7 as u8], out), as specified in §12.

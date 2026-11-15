# honki enforces a declared T& local's right only on its own growth

A local declared `T&` holds the write right its type writes (language §9.6,
§9.7), but `honki` enforces it only where the local itself grows. With
`var values: i64[>..] = [1, 2]; let r: i64[>..]& = values;`, `honki`
accepts growth through a nested function (`fn h() { r.push(1); } h();`), a
re-borrow (`let q .= r; q.push(3);`, or `let q: append i64[>..]& = r;`), a
lend to `g(x: append i64[>..]&)` or `g(x: i64[>..]&)` that pushes, an
optional `let r: i64[>..]&? = values;`, and a field path
(`let r: S& = s; r.items.push(1);`); it also accepts
`var r: i64[>..]& .= excl values; r.pop();`, which `honk0` and `honkc`
reject ("shrinking r needs the excl right"). Fix: carry the declared right
through captures, re-borrows, lends, optionals and field paths, and reject
an `excl` lend into a destination not declared `excl`.

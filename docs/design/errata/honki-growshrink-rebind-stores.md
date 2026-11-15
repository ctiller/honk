# honki misses stores a grow-shrink rebinding makes unsafe

Language §5.2 judges a rebinding's stores around loops and at each call of
a nested function, but `honki` accepts: a loop storing `s`, first read out
of a field, before `s = related[..]` (`entries.push(Entry { text: s })`);
`fn mv() { s = related[..]; } mv(); h.f = s;`; and a nested function storing
through `hs.push(H { f: s })` or `h.f = s[0..1]`. Each prints the byte pushed
after `related.clear()`. Fix: treat field-read starts, rebinds inside nested
functions and every store form.

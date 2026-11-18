# honki roots a reference result through a root struct argument nowhere

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`): a
reference result is rooted in what its arguments name; §3.4
(`docs/design/language/03.4-placement-rules.md`) makes each component of a
root struct a storage of its own. `honki/check/roots.honk` (`root`, via
`lent_place`) roots `head(s)` below only when s holds the result's type
in one place; S holds i64 in two components, so r gets no root and the
lend of s to relay, which may clear s.first, is accepted (honki prints
`1`; `tests/errors_tc/root_owner_call_shrink.honk`, listed):

```honk
root struct S { first: i64[>..<], second: i64[>..<] }
fn head(s: S&) -> i64& { s.first[0] }
fn clear(s: excl S&) { s.first.clear(); }
fn relay(s: excl S&) { clear(excl s); }
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    var s = S { [1], [2] };
    let r .= head(s);
    relay(excl s);
    print(f"{r}");
}
import os;
```

Rooting such a result at the owner s (an inexact root) fixes this, but
`tests/storage/root_global_components.honk` then fails: its
`state.first.index_of(r)` for `let r .= add(state, 7)` needs a reference
rooted at the array itself (§3.3), which honki now accepts only because r
is rooted nowhere. Open: how §3.3 judges index_of on a reference result
the caller can root only at the owner (a runtime check, or the callee's
body consulted); then root the result at the owner and add the program
above's ok counterpart.

# `honki` misses parameter-vs-local `.=` depth checks for slices, static/global args, and uncalled functions

Language §9.2 (`docs/design/language/09.2-roots-and-depth-check.md`,
"Rebinding and loops") forbids rebinding a reference with `.=` between a
parameter's root and a callee local at a different scope depth (only a
call-site temporary ties at outermost depth 1).

Three cases are still accepted by `honki check` (exit 0) while rejected
by `honk0` and `honkc` (exit 1):

1. `honki/check/indexing.honk` (`note_ref_call`, line 284): skips
   recording calls in `g.ixcall` unless a parameter is `TK.Ref` or
   `view_fields(g, pt) > 1`, so `fn f(s: const u8[:]) { var loc: u8[3] =
   [1, 2, 3]; var r: const u8& = s[0]; r .= loc[0]; }` called as
   `f(arr[..])` is accepted.
2. `honki/check/indexing.honk` (`rebind_requirements`, line 339):
   `if rp.name < 0 { continue; }` conflates temporaries with static data
   (`"abc"`) and globals (`let G: u8[3] = ...; G[..]`), accepting
   `f(d, "abc")` and `f(d, G[..])`.
3. `honki/check/rebind.honk` (`depth_rebind`, lines 717-725): deferring
   all depth-1 parameter-vs-local rebinds to `g.ixcall` accepts uncalled
   functions such as `fn f(pool: Node[>..]&) { var loc = ...; var n:
   Node& = pool[1]; n .= loc; }`, even though mutable `T&` parameters
   cannot bind to temporaries (§9.2).

Fix: record slice/view-parameter calls in `note_ref_call` (or check
`rbreq` for them), distinguish temporaries from static/global roots in
`ixarg`/`rebind_requirements`, and reject depth-1 parameter-vs-local
rebinding immediately when the parameter cannot bind to a temporary.

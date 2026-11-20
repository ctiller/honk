# honki stops the JSON cases at tree.honk 143:26, before the narrowed return

`docs/findings/honki-narrowed-optional-return-root.md` says
`tests/stdlib/stdlib_json.honk`, `tests/lifetimes/nested_rebind_loop.honk`
and `tests/threads/thread_static_views.honk` fail at `stdlib/json/tree.honk`
156:34. `honki check` rejects each first at 143:26 (`last.next .= node`):
"a relative reference must point within the same root as its location
(§3.9); this reference is rooted at doc". There `last` is also rebound by
`last .= o.last`, read back out of `outer` (language §9.5,
`docs/design/language/09.2-roots-and-depth-check.md` Rebinding and loops).
Whether §9.2 makes that link valid is undecided here.

Fix: name this error in that finding as what blocks the three cases, and
decide whether the read-back rebinding keeps one exact root (then honki is
wrong) or not (then the cases' parser must not link through it).

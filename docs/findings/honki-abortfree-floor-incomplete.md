# Reference checker rejects floor-valid abortfree functions

`docs/design/04.2-proof-automation.md` keeps facts across an assignment as
facts about the earlier value and tracks `.len` across `pop_n` and the rest;
`docs/design/language/10-compilation-model.md` §10.5 judges abortfree also on
monotonicity and modulo facts. `honki/check/affacts.honk` drops a fact whose
place changes and counts only literal-initialized locals' lengths, so
`honki check` rejects:

* `var i = j; if 0 <= i && i + 1 < a.len { i += 1; return a[i]; }`;
* `if v.len >= 3 { v.pop_n(2); return v.pop(); }` (`v: excl i64[>..<]&`);
* `var i = 0; while i < a.len { t += a[i]; i += 1; }`;
* `if a.len > 0 && k >= 0 { return a[k % a.len]; }`.

No case covers these. Fix: implement those facts with an ok case each, or,
if §10.5's list is not meant to bind abortfree, say so there (undecided).

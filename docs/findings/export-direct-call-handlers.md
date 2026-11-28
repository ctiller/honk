# Which handlers serve an `export fn` called directly from Honk?

`docs/design/language/07.11-c-exports.md` lets Honk call an `export fn`
directly (the call needs `Foreign`). `docs/design/03.6-entry-points.md` makes
an export an entry point: defaults for the capabilities its row names are
installed "where that entry point starts, and nowhere else", and its other
operations, `Check` and `Abort` included, are unhandled there (language
§9.3: report and exit 70).

Neither says what a direct Honk call of an export does with the handlers
around the call: whether the export's operations (a failed check, an abort,
a defaulted capability) go to the caller's `with` handlers, as for any call
(effects §3.4), or to the export's entry defaults, as when C calls it.

Question: does a direct call of an `export fn` from Honk run in the caller's
handler context or in the export's own entry context? honkc/le/EFFECTS.md
specializes per handler context, so the answer decides whether such a call
takes the export's entry body or a copy for the caller's handlers.

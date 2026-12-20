Effect completion and parameter-default handler binding

Run with an already built compiler:
  python3 honkc/tc/testdata/effect_defaults/run.py --honkc /path/to/honkc --out /tmp/effect-defaults

Completion probes distinguish typed unsigned complements, narrow integer widths,
the minimum signed value, and explicitly global qualification from parameters
and caller locals. A true unsigned predicate, a parameter-dependent predicate,
and a global initialized by a call must remain potentially resuming.

Method defaults run with the handler at each omitted-argument call. Explicit
arguments need no handler, nested defaults retain that handler, and omitting an
argument in an empty effect row must still report the unhandled capability.

Adversarial method probes keep builtin array push ahead of a global push
function, nominal-namespace methods ahead of lexical functions, and separate
handler-bound default copies at separate executable call sites. An unused
competing overload needs a capability unavailable at the selected call.

Defaults retain declaration-scope helper lookup even when the caller declares
an effectful helper with the same name. A trailing generic block does not
suppress an ordinary omitted argument. Receiver probes distinguish a local
boolean shadow from its integer parameter, restore the parameter outside a
nested block, and infer a nominal receiver from a struct initializer. Their
callee bodies contain no dummy capability calls: only omitted defaults need
the handlers advertised by the callers.

A handler that captures a caller local also checks the specialization
environment retained when a prepared default calls its generated operation.

In nested withs, an f-string's hook is the copy of the innermost with around
it, also beside a nested function that renders through the hook.

Method receiver handler binding

Run with an existing compiler:
  python3 honkc/tc/testdata/method_receivers/run.py --honkc /absolute/path/to/honkc --out /new/output/directory

The expected outputs derive from the selected method and installed Value
handler. They cover a reference-returning call, generic call, conditional,
function value, generated program handle, nominal namespace priority, an
array builtin colliding with a global function that has an effectful default,
and the same collision on an array field of a struct reference, where the
global function needs a capability.
These are intended-valid programs, including broader gaps retained for
stable-versus-current attribution; a baseline failure does not change its
semantic oracle.

Deferred namespace groups must retain unavailable method presence. Selecting
that namespace reports its missing handler, while a competing method in an
unused namespace must not require its unavailable capability. The latter
includes a partially handled method body to check that preparing it is inert.

The partial_overload pair places the available integer and unavailable boolean
methods in one nominal namespace. Binding Value must retain both signatures:
the integer call returns 3 + 4 + 7 = 14, while the boolean call must report
Unavailable rather than fall through to a competing global method. The same
source declarations and handler are used in both inputs; only the written
argument changes. No unused overload body may execute or require its handler.

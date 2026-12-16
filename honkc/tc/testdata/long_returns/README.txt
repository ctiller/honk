What a reference or holder carried by `return ... from` may point into
(§7.9, §9.2).

Each call the return leaves names its argument's storage as its own
parameter's, so the target's caller must judge the result by the argument:
through one call or several, through a second call of the same callee with
another argument, and through a recursive call that passes its parameters on
in another order (§7.8). Static data depends on no argument.

The same holds where the return is made by a handler or an `unwind`, and
where the target is itself in the cycle: such a cycle must settle.

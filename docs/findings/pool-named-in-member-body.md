# Which pool a capability names inside its handler's member body

`docs/design/03.4-handler-scope.md` handles a member call in a handler's
member body outside the `with` that installed it, while
`docs/design/03.7-capability-instances.md` says nothing of what
`Graph.nodes` names there. `honki/run/effects.honk` (`handler_at`) and
`tests/coverage/eff_index_borrowed_pool.honk` (`last`) take it as the
running handler's own pool, so `honki` accepts, in `handler Arena(nodes:
append i32[>..]&) for Pool`:

```honk
fn last() {
    let i = (nodes.len - 1) as (u32 in Pool.nodes);
    let outer = Pool::nodes();
    outer[i]
}
```

and, with `Arena([9])` around `Arena([1, 2, 3])`, `Pool::last()` fails
at `outer[i]` with `index 2 out of bounds (length 1)`: an index type
indexes an array it does not bound.

Options: `Graph.nodes` in a member body names the pool of the
installation outside (as its member calls do); or the handler's own, and
`Graph::m()` there returns a type no index of it may index; or naming a
capability's pool in its own handler's member bodies is an error.

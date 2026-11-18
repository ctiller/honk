# Whether an outer handler's member may hand an outer pool index into a nested with

`docs/design/03.7-capability-instances.md` forbids a value naming a pool
to outlive its `with`, and a nested `with` while a value naming the outer
pool is live, but says nothing of a capability whose member's type names
another capability's pool. `honki` (`honki/check/poolregion.honk`)
accepts, under `with Arena(a)` with `a` = `[1, 2, 3]`, `b` = `[5]`:

```honk
capability Get { effect get() -> u32 in Pool.nodes; }
...
with Get { effect get() { resume 2 as (u32 in Pool.nodes) } } {
    with Arena(b) { print(f"{Pool::nodes()[Get::get()]}"); }
}
```

and fails at run time with `index 2 out of bounds (length 1)`, though an
index type needs no bounds check
(`docs/design/language/03.11-index-and-bound-types.md`).

Options: an installation of such a handler is a borrow naming the outer
pool (the nested `with` is an error); or a member result naming a pool is
read at the call's installation and the handler's value checked against it.

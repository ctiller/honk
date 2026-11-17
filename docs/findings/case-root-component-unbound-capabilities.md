# Root-component pool case uses unbound capabilities

`tests/storage/root_component_pool.honk` expects success but uses undeclared
`PA`, `PB`, and `PC` as explicit capability arguments, starting with
`Node<PA>` at line 50. Its handlers are installed with unnamed `with`
statements; no declaration binds these three names.

`docs/design/03.7-capability-instances.md` specifies ambient capabilities
and removes named handler instance variables. The corresponding capabilities
in this case are `Comps`, `Slots`, and `Seeds`.

Replace the stale arguments with those declared capabilities, then validate
the remaining source and oracle. An implementation must not infer bindings
for the undeclared explicit arguments merely because a handler is installed.

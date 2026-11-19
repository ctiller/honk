# Pool-construction rejection points inside the field name

`tests/errors_tc/construct_grow_push_inpool.honk` expects 19:34 for
"cannot call grow", but column 34 is the `e` in `key`:

```honk
    P.push(N<Graph>{link: P[0], key: grow<Graph>() });
```

The offending `grow` starts at 19:38. `docs/rules/review.md` requires
rejection coordinates to select the token the message names;
`docs/design/07.2-diagnostics.md` counts columns from 1.
The construction restriction remains §1.3(4) of
`docs/design/language/01-core-concepts.md`.

At main b6c9e344, `honk0 check` rejects at 19:38. Its message also uses
`__i0_arg_nodes` and `P` instead of the oracle's `Graph.nodes`; correcting
the column would not fix that separate compiler diagnostic mismatch.

Fix: review a change of the column oracle from 34 to 38, retaining the
input and intended rejection message.

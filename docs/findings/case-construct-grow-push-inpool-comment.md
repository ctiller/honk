# `construct_grow_push_inpool`'s comment names a different pool than its oracle

`tests/errors_tc/construct_grow_push_inpool.honk` carries the comment
`// error: cannot call grow, which grows g.nodes: the element pushed into
g.nodes is still under construction`, while its `message` key is
"cannot call grow, which grows Graph.nodes: the element pushed into
Graph.nodes is still under construction". A case's comments are claims
(`docs/rules/testing.md`); this one no longer matches what the case tests.

Fix: update the comment to the message's `Graph.nodes`.

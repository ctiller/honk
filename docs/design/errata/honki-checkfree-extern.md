# honki's checkfree rejects extern fn callees

honki rejects a `verified(checkfree)` function calling an `extern fn`
("calls fmod, which is not checkfree"), though proofs §4.1 allows `extern
fn` callees. Fix: let them through.

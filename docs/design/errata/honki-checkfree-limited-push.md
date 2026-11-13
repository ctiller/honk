# honki's checkfree lets every push through

`judge_checkfree_fn` in `honki/check/checkfree.honk` passes `var a:
i64[..2] = []; a.push(1); a.push(2); a.push(3);` in a `verified(checkfree)`
function, whose run then fails "capacity exceeded"; `Check::capacity` is a
bounds check (proofs §4.1, language §9.3). Fix: a push onto a limited array
is a capacity check.

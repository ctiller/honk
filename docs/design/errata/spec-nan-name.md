# nan as a name is ambiguous

Language §14.1 lists `nan` among contextual keywords, valid identifiers
outside their syntactic forms, but `nan` has no syntactic form: with a
parameter named `nan` in scope, `assert nan == 5` names either, and `f ==
nan` for `f: f64` is either a compile error or a real comparison (proofs
§4.6). Fix: say where `nan` is the ghost value and where it is a name.

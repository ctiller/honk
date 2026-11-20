# honki verdicts on float literal parameters and handler borrows that no case pins

Each program needs an acceptance case under `tests/`.

1. Accepted: `fill(fs, 1.0000000596046448, 1); fill(fs,
   -1.0000000596046448, 1); fill(ds, 0.1, 1);` with `fn fill<A, T>(xs:
   A&, v: T, n: i64) { for i in n { xs.push(v); } }`, `fs: f32[>..]`,
   `ds: f64[>..]` (main: "expected a value of type f32, got f64").
   `docs/design/language/07.7-generics-and-monomorphization.md` (§7.7):
   a literal alone binding a type variable is a literal parameter that
   adapts where it is used. honki prints `[1.0000001, -1.0000001] [0.1]`,
   rounding at `f32` from the literal's text; whether that or rounding
   from its `f64` (`[1.0, -1.0]`, as `honkc run` prints) is right is
   undecided (`docs/findings/float-literal-parameter-rounding.md`), so
   the case's expected output waits on that ruling; the accept does not.
2. Rejected: `with Sizer(&G) { G = f"x"; print(f"{Sz::size()}"); }`
   (`handler Sizer(G: u8[>..]&) for Sz`), at the assignment: "cannot
   assign G while Sizer's borrow of it is live". Effects §3.7
   (`docs/design/03.7-capability-instances.md`): a handler's storage is
   live for the whole region; §9.6: a whole assignment is excl.
   `docs/findings/honki-with-borrow-nested-assign.md` lists the region's
   other excl uses honki still accepts.

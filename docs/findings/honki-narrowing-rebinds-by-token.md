# `honki` reads what may rebind a narrowed local from tokens, by spelling

`rebinds_null` in `honki/check/optional.honk` decides whether a stretch of
source may rebind a narrowed local to null (language §3.8) by scanning
tokens for the local's spelling. Four things go wrong:

1. It finds the stretch by a binary search of `Ast.toks` on offset, but
   the tokens of each hole of an interpolated literal follow their file's
   (`parse_fstr_hole` in `honki/syntax/parse_primary.honk`), so they are
   not sorted. With several literals ahead of the function the search
   reads nothing or the wrong tokens: a loop that reads a narrowed `o`
   and then runs `o .= null` is accepted, and the run ends stuck.
2. A hole's tokens are not in the stretch it reads: the same loop with
   the rebinding written in a hole (`f"{if c { o .= null; 1 } else { 2 }}"`)
   is accepted where the program holds no other literal.
3. It takes the first `{` after a nested function's name for its body,
   which is its effect row's where it writes one: a never-called
   `fn clear() -> i64 / {} { opt .= null; return 1; }` in the loop body
   un-narrows `opt`, and a valid program is rejected.
4. It matches by spelling, so it un-narrows `o` for a shadowing local `o`
   rebound in an inner block, for a field (`s.o .= null`), and, in a
   plain function, for a use of a name that a nested function of another
   function also has.

`honk0` and `honkc` judge all four as the specification does;
`tests/typing/narrowing_after_interpolations.honk` is the accepted program
the first two shapes are rebindings of.

Fix: judge the stretch's nodes, not its tokens (a hole's expression is a
node of it), take a nested function's body from its declaration, and
resolve each name to its declaration, with one case for each shape above.
Reading more tokens without resolving names rejects valid programs that
today's misses let through.

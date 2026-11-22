# float_let_literal_{written,nested}.honk still require a conditional literal-use diagnostic

Language §6.3 (`docs/design/language/06.3-conversions.md`) specifies that a
reference to an unannotated adaptable float `let` is read-only (`const f64&`)
unconditionally, whether or not an `f32` use appears.

`tests/errors_tc/float_let_literal_written.honk` and
`tests/errors_tc/float_let_literal_nested.honk` state this unconditional rule
in their comments, but their `message:` frontmatter still requires
`"k is bound to a writable reference here, through which it may change, while the use as a literal at"`
(and `float_let_literal_written.honk:11` still has a stale `// error:` comment
referencing line 12), forcing implementations to condition the diagnostic on
finding an adapting use. Without an `f32` use, `honk0 check` already rejects
binding an adaptable float `let` to a writable `f64&` with
`cannot assign through this path (const, or a read-only instantiation, §9.5)`.

Update the `message:` oracles (and stale `// error:` comments) of both cases
to match §6.3's unconditional read-only rule, and add a reject case with no
`f32` use.

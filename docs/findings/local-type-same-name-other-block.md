# A block-local type named like another block's local type is rejected

`docs/design/language/11.1-modules-and-globals.md` ("Scopes"): "Scopes
nest, innermost first: 1. A block, with scopes its `let`/`var` open, then
outer blocks." and "Two declarations of one name in one scope are an
error unless both are functions: ... among a block's
`fn`/`struct`/`enum`/`type` declarations". `docs/design/language/03.2-structs.md`
("Local declarations"): a block's `struct`, `enum`, or `type` "is local to
that block ... and takes no namespace".

Two functions that each declare their own block-local `struct Box`
declare it in different scopes:

```honk
import os;
fn a() -> i64 {
    struct Box { value: i64 }
    let b = Box { value: 1 };
    b.value
}
fn c() -> i64 {
    struct Box { value: i64 }
    let b = Box { value: 2 };
    b.value
}
program main(args: const u8[:][:]) / { Stdio, Foreign } {
    print(f"{a()} {c()}");
}
```

The text above makes this valid (it should print `1 2`). honk0 and honkc
(before and after the local-identity work on branch r8-local) reject the
second declaration at 8:12 with "type name already declared: Box": a
block-local type is entered into its namespace's type table by name
(honk0 `parser/mod.rs` `finish_struct_decl`, honkc
`front/p0_mod.honk`), so a second block's declaration collides with the
first. honki's handling is described in
`docs/findings/honki-block-type-hiding.md`. No acceptance case covers two
blocks declaring a type of one name; the local-identity cases all use one
`Box` per program.

The spec text settles the behavior; what is missing is a case (for
example `tests/typing/local_struct_same_name_other_block_ok.honk` with the
program above) so the compilers can be fixed against it.

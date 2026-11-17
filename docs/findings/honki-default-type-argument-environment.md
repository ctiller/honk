# Default type arguments cannot name earlier parameters

`docs/design/language/07.1-declarations-and-generics.md` permits a default
type argument to name earlier parameters. `honki/check/generic.honk` calls
`default_targ` without binding the already supplied arguments:

```honk
struct Cell { n: i32 }
fn update<T, U = T>() -> i32 {
    var x: U = Cell { n: 17 };
    return x.n;
}
program main(args: const u8[:][:]) / {} { update<Cell>(); }
```

Interpreters built from `35b8ed5c` and `40871dcb` both reject the default
`T` as an unknown type. Resolve each default in an environment containing
the declaration's earlier supplied or inferred type arguments, including
their qualification.

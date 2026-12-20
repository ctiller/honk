# Whether using a declaration without `pub` from another module is an error

```honk
// lib.honk
fn hidden() -> i64 { 4 }
pub fn shown() -> i64 { hidden() + 1 }
```

```honk
// main.honk
import os;
import .lib;
program main() / { Stdio, Foreign } { print(f"{shown()} {hidden()}"); }
```

What the text says: `docs/design/language/11.1-modules-and-globals.md`
(§11.1, Packages): "Top-level declarations are order-independent across
modules; `pub` marks exported ones." It does not say what a use of one that
is not exported is, nor what it is exported from: the file, the package
(the sentence's paragraph), or the namespace (files may share one).
`docs/design/03-effects-and-lowering.md` (§3) gives `pub` one other
meaning: "`pub` functions state their unhandled row explicitly".

honki and honkc both run the program above and print `5 4`.

Tests that call another module's declarations without `pub`:
- `tests/packages/pkg_basic.honk` calls `greet::hello`, `greet::extra_code`
  and `tools::twice`, from other packages. None of them is `pub`.
- In package `greet`, `greet.honk` calls `internal_code` and `helper_code`,
  each from a file of its own.
- `tests/stdlib/stdlib_base64.honk` calls `base64::decode`
  (`stdlib/base64.honk`), which is not `pub`. 17 of the standard library's
  591 top-level `fn`s are `pub`.

Question: is using a top-level declaration without `pub` from outside what
declares it an error? If so, is that the file, the package, or the
namespace?
